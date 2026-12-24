# TakeoffCraft gap worklist — JS 0.16.0 vs Rust main bd6d3027

Hand-checked from the automated function-name measurement (`gap016/out-takeoffcraft-016.json`).
Scope: the top 30 logic (non-UI) modules by `unmatched_lines` plus every module with >= 200 unmatched lines
(11 more) — union = **41 modules, 12,010 unmatched lines** inspected.

## Summary

- **Inspected:** 41 modules, 12,010 unmatched (measure is name matching only; it both over- and under-counts).
- **Genuine remaining JS logic:** **~745 lines in 4 modules**, all PARTIAL: rvt-reader 360, agents 260, model 70, export 55.
- **Slices at ~400 lines:** **4** (1 per module).
- **PORTED (3, 459 unmatched):** live, live-crypto, live-client — the shared Studio Live modules are ported in
  `studio/live/src/` and `apps/takeoffcraft/takeoff/src/live_*.rs`, under different function names / browser glue removed.
- **ABSENT:** none in scope. `addons` (1,874) is the add-on platform, **out of scope by owner decision** (see below).
- **UI / shared shell (33 modules, 8,554 unmatched):** browser bindings replaced by egui, or shared shell modules
  (host, addons, hosted-client, live-classroom, live-presence, live-follow, handoff) tracked outside TakeoffCraft.

| Metric | Lines |
|---|---:|
| inspected modules | 41 |
| inspected unmatched (measure.py) | 12,010 |
| inspected logic lines | 13,247 |
| **estimated genuine remaining JS logic lines** | **745** |
| slices at ~400 lines (per-module ceil) | **4** |
| out of scope (`addons`, owner decision) | 1,874 (upper; 5 slices if ever in scope) |
| UI / shared shell not counted as logic | 8,554 JS lines in 33 modules |

`genuine_lines` = only the PARTIAL hand corrections; UI / shell modules and out-of-scope `addons` are 0. It excludes
egui UI work for dialogs that have no egui counterpart yet (countall-ui, learn-ui, prices-ui) — see below.

### Name-matching corrections found by hand

- **Big `mount*` wrappers are UI, not logic.** 20 of the 41 modules are one `mount*/create*/open*` function
  (`mountDialogs` 418, `mountLearn` 350, `mountCountAll` 289, `attachClassroom` 450, `attachPresence` 243,
  `attachFollow` 243, `mountOverlay` 251, `mountAutoCount` 211, `mountDraft` 209, `mountView3d` 204, `mountPick` 198,
  `openCadCount` 175, `mountClipboard` 165, `mountSheetList` 164, `mountTools` 151, `mountItemProps` 146, `mountFiles` 131,
  `mountProject` 131, `mountNotes` 124, `mountCadGeom` 119, `mountPrices` 116, `mountSelect` 98, `mountArcMode` 92,
  `mountScales` 68, `mountTagQty` 55, `mountSnapIndex` 51, `mountSheetNav` 50, `mountActions` 46). They are the
  0.10/0.11 PERF.71 split of `takeoffcraft.js` `init()`; their DOM-free halves are ported and the UI is egui.
- **`live.js` is fully ported, under JS names that do not match.** `createLive` 263, `createLiveAdapter` 33,
  `presenceView` 22, `joinFromPage` 3 are implemented in `studio/ui-egui/src/takeofflive.rs` (`diff`, `applyOp`,
  `invert`, `touched`, `validate`, `claimIds`, `releaseIds`, `shared`, `snapshot`/`load`, `TkAdapter`/`TkLive` over
  `cc_live::doc::Adapter`) plus `live.rs`/`liveapps.rs`. Not a 321-line gap.
- **`live-crypto.js` and `live-client.js` are ported in the shared `studio/live` crate** (`crypto.rs` with
  `JoinerHandshake`/`HostHandshake` over `spake2`, `seal`/`open`/`rekey`, `new_code`, `parse_link_secret`; `client.rs`
  with the numbered edit client; `ws.rs` transport; `markupcraft/live_crypto.rs` `new_link_secret_from`). Only
  browser glue (WebSocket transport, `location`/history invite parsing, `CompressionStream`) is replaced.
- **`rvt-reader` is mostly NOT ported, but one big function is.** `openCompoundFile` (146 ln) and `parseAtom` (43 ln)
  are covered by BimCraft's `apps/bimcraft/bim/src/libitem/rfa.rs` (`Cfb`, `parse_atom`, `read_revit_family`); the full
  Revit reader is still open (`docs/forward-port-takeoffcraft-0.14.md` K.14: "Open: … RVT reader"). Estimate 360 not 509.
- **`agents.js` `installAgents` (177 ln) is a real gap, unlike CadCraft's `installParametric`.** It registers 24 tools;
  Rust MCP exposes only the 6 tools of 0.5 (`studio/mcp/data/live-tools-0.5.json`); 18 are absent. The engine for
  almost all of them already exists (legend, countall, prices, supply, carbon, cad_ui/cadset/cadcount/cadgeom, model
  `add_items`/`add_marks`, DetailCraft USD writer), so the remaining work is tool layer + newer answer fields.
- **`model.js` matched functions hide a real gap.** `measureMark` (26), `quantities` (43), `itemVars`, `estimate` are
  matched by name, but the Rust versions are 0.5-level: `MARK_EXTRAS` lacks `opens`/`junc`, `Measure::Linear` has no
  `openSqft`/`juncSqft`/`headSqft`, `Tot` has no such fields, and `item_vars` uses `length*height` instead of
  `wallArea(...).net`. The 0.10 BK.11 wall openings / BK.42 measurement-method work is missing from the model layer.
- **`export.js` matched `estimate_sheets` hides newer rows/notes.** All worksheet builders are inlined in Rust
  `estimate_sheets`; still missing the LC.13 leveling sheet, the sign-off text lines, custom columns, and the newer
  `rowNote` variants (noRate, wallArea head/junc/net, subcontract, awarded, given/typed/origin).
- **`host` / `addons` are shared shell copies in every app** (owner session shell). `host` is replaced by native code;
  `addons` is out of scope (AGENTS.md: add-ons are scripts/data through the command API, "no add-on is ported yet";
  docs/forward-port-0.16.0.md says add-ons are not in the public tags and the port does not depend on them).
- **`hosted-client` is Studio shell, not TakeoffCraft logic** (sibling worklists route it to the shell track; docs
  0.16.0 puts "the hosted connector" under Left for later). 0.

## Worklist

| module | unmatched | class | evidence (Rust) | feature / missing | est. lines | slices |
|---|---:|---|---|---|---:|---:|
| host | 2854 | UI | Shared shell host adapter (byte-identical copy every app). Replaced suite-level, not by name: `studio/mcp/src/rpc.rs` (dispatcher / JSON-RPC / MCP), `schema.rs` (`checkSchema`), `live.rs` (control relay / `makeControl`), `studio/cadcraft/src/control.rs` (control port), `main.rs` (`recent.json`), `ui-egui/src/hub.rs` (recents). Largest: `createControlRelay` 444, `makeControl` 426, `createDispatcher` 260, `mountRecent` 245. | Browser host APIs (FSA/IndexedDB, DOM dialogs, assistant prefs UI, DOM relay). Shell work; docs note web storage `Kv` is not being ported (native app). | 0 | 0 |
| addons | 1874 | ABSENT (out of scope) | Shared shell add-on loader (byte-identical copy). No Rust loader: only `apps/markupcraft/markup/src/addons.rs` `clean_addon_data`; AGENTS.md "addons/ — a page: no add-on is ported yet", add-ons are scripts/data through the command API; docs/forward-port-0.16.0.md: not in public tags, port does not depend on them. Largest: `ownDataHost` 1475, `checkManifest` 75, `liveHost` 77, `linkPackage` 64. | Add-on platform (manifest check/signature, IndexedDB package cache, link/install, jobs/live/own-data hosts). Out of scope by owner decision. | 0 (upper 1874) | 0 |
| live-classroom | 583 | UI | Shared Live class room. Pure/controller half ported: `apps/takeoffcraft/takeoff/src/live_classroom.rs` (`wire_op`, `check_wire_ops`, `ClassStore`, `ClassCtl`, `route_mode`, sealed wire, snapshot, tick), crypto `studio/live/src/classroom.rs` + `crypto.rs`, egui `studio/ui-egui/src/takeoffclass.rs` (`ClassUi`, `panel`, `tick_class`, `sealed_step`, `inbound_wire`). Remaining `attachClassroom` 450 + `mountUi` 126 are DOM/event glue. | Browser attach / page entry points, replaced by egui `takeoffclass.rs` + `liveapps.rs`. | 0 | 0 |
| rvt-reader | 509 | PARTIAL | Part ported in `apps/bimcraft/bim/src/libitem/rfa.rs`: `Cfb` compound-file reader (~`openCompoundFile`, 135 ln), `unxml`, `parse_atom` (~`parseAtom`), `read_revit_family` (BasicFileInfo presence + PartAtom, part of `readRevit`). No ProjectInformation, TransmissionData, RevitPreview4.0, `checkCompoundFile`, or partial compound file anywhere. Docs K.14 "Open: … RVT reader". | Missing: `readRevit` full (43), `readRevitPartial` (39), `openPartialCompoundFile` (182, cut-off recovery), `checkCompoundFile` (11), `parseBasicFileInfo` (24, UTF-16 key:value release/build/worksharing/last path), `unzipFirst` (20, ProjectInformation), `parseTransmission` (15, links/keynotes/CAD imports), `extractPng` (18, preview), `utf16Find` (8). Adjacent: `rvt-convert.js` 37 unmatched (`convertRevit`/`previewSupport`), `modeltakeoff-takeoff.js` mount (UI). | 360 | 1 |
| dialogs-ui | 418 | UI | Single `mountDialogs` = page bindings for bid summary/proposal PDF, bid packages/leveling, assembly + price library, trade packs. Engines ported: `bid.rs`, `bids_ui.rs`, `level.rs`, `library.rs`, `packs.rs`; egui `studio/ui-egui/src/takeoffbids.rs`, `takeoffprops.rs`, native file dialogs. | Browser dialogs replaced by egui/native. Library/packs dialog coverage in egui not confirmed (see uncertainties). | 0 | 0 |
| learn-ui | 350 | UI (not in egui) | Page side of Learned (dialog, offer bar, Auto-count find, "Same as last job", condition sets, assembly suggestions, repeat on every page). Engines ported: `apps/takeoffcraft/takeoff/src/learn.rs` + `learn_apply.rs`. No Learn dialog in `studio/ui-egui/src/takeoff*.rs`; docs K.5 "Open: dialog/editor and picker". | `mountLearn` browser dialog; egui panel not built (UI work, not counted). | 0 | 0 |
| live | 321 | PORTED | `studio/ui-egui/src/takeofflive.rs` implements `createLive`: `diff`, `applyOp`, `invert`, `touched`, `validate`, `claimIds`, `releaseIds`, `shared`, snapshot/load, `TkAdapter`/`TkLive` over `cc_live::doc::Adapter` (ops add/del/set/key/top/ord/file, ID_BLOCK 1e6, personal seq, dependencies). Adapter/presence/join browser glue replaced by `takeofflive.rs` + `live.rs`/`liveapps.rs`. | None (`createLive` ported; browser glue replaced). | 0 | 0 |
| agents | 315 | PARTIAL | Core ported in `studio/mcp/src/takeoff.rs`: `items_list`, `summary`/`takeoffSummary`, `quantities_with`, `estimate_of`, `export`. Tools exposed: 6 of 0.16's 24 (`studio/mcp/src/defs.rs`, `data/live-tools-0.5.json`, `studio/cadcraft/src/control.rs` `live_run`). Engines for the other tools exist: `legend.rs`, `countall.rs`, `prices.rs`, `supply.rs`, `carbon.rs`, `cad_ui.rs`/`cadset.rs`/`cadcount.rs`/`cadgeom.rs`, model `add_items`/`add_marks`, DetailCraft `usd*.rs`. | Missing 18 tools: `marks_select`, `items_add`, `marks_add`, `legend_open`, `legend_count_start/status/result/add`, `prices_list`/`prices_apply`, `supply_check`, `carbon_check`, `cad_sheets`, `cad_catalog`, `cad_count`, `cad_count_add`, `cad_measure`, `usd_export`. `takeoff_estimate` is 0.5-level (no `itemId`/`markCount`/`marks`, `missingRate(s)`, `layout`, `signoff`, `handover`); `takeoff_quantities` sheet branch lacks `layout`; `addItemsTo`/`addMarksTo` handlers missing; CAD helpers `drawingScales`/`cadSheetRows`/`cadCatalog`/`runCount`/`cadCount`/`cadCountAdd`/`cadMeasure` (70 ln) not ported as wrappers. `installAgents` 177 is large because 18 of 24 registrations are absent. | 260 | 1 |
| countall-ui | 299 | UI (not in egui) | Page side of Count everything. Engine ported: `countall.rs` (`decide`, `without`, `plan_items`, `sheet_links`, `run_count_all`, `blank`) + `legend.rs` (`read_legend`, `search_sheet`, `distinct_turns`) + `matchbox.rs`. No Count everything panel found in `studio/ui-egui/src/takeoff*.rs` (docs K.5 review UI open; review bar landed in comparison panel). | `mountCountAll` 289 browser dialog/run; no egui counterpart found (UI work, not counted). | 0 | 0 |
| live-presence | 273 | UI | Pure parts ported: `apps/takeoffcraft/takeoff/src/live_presence.rs` (`person_colour`, `clean_name`, `presence_body`, `read_presence`, `cap_boxes`, `points_box`, `box_rect`, `ease`, `camera_mark`, `three_to_screen`/`three_to_model`, `people_order`/`person_rows`) + `live_shared.rs`; egui `studio/ui-egui/src/presenceoverlay.rs` (`draw_presence`, `draw_cameras`). Remaining `attachPresence` 243, `threeView` 29 are DOM/three.js glue. | Browser overlay attach / people list / three.js camera replaced by egui. | 0 | 0 |
| live-follow | 271 | UI | Pure parts ported: `live_follow.rs` (`view_body`, `fit_units`, `same_2d`, `same_3d`, `ago_key`, `three_follow_snap`/`apply`, `FollowTracker`) + `live_shared.rs`; egui `studio/ui-egui/src/takeofffollow.rs` (`follow_step2d`, `follow_tick`, follow chip). Remaining `attachFollow` 243, `threeFollow` 28 are DOM/three.js glue. | Browser follow attach / three.js camera replaced by egui. | 0 | 0 |
| overlay-ui | 251 | UI | `takeoffcraft.js` init bindings for the sheet overlay (marks, count markers, previews) using `geom.js`, `countmarker.js`, `measureMark`. Engines ported: `geom.rs`, `model::measure_mark`, count markers; egui sheet view `studio/ui-egui/src/takeofftools.rs` draws marks/count markers. | `mountOverlay` browser overlay bindings. | 0 | 0 |
| export | 218 | PARTIAL | Mostly ported in `apps/takeoffcraft/io-takeoff/src/export.rs` + `xlsx.rs`: `estimate_csv`, `estimate_sheets` (inlines Estimate/By sheet/Marks/Scales/Page sizes/Areas/Alternates/Notes/Bid/Summary/Materials+Quote/Division), `alternate_rows`, `area_rows`, `material_list`, `takeoff_summary`, `by_division`, `spot_elevations_csv`, `markup_rows`. Missing: LC.13 leveling sheet 21 (`level::leveling` exists), `signoffNote`/`signoffLines` 11, custom columns `colCells` 5, and `row_note` is the 0.5 version (no noRate, wallArea head/junc/net, subcontract, awarded, given/typed/origin; ~16). | Missing leveling worksheet, sign-off text lines, custom columns, newer row-note variants. | 55 | 1 |
| hosted-client | 212 | UI | Shared Studio shell connector (0.8 AC.3, docs/AI-CONNECT-HOSTED-SPEC.md §6): outbound relay WebSocket, cap intersection, untrusted-frame checks, scrubber, per-session ceiling. No Rust hosted-relay client; docs/forward-port-0.16.0.md puts "the hosted connector" under Left for later (web/account). Not TakeoffCraft domain logic. | Studio shell/host connector — route to shell track; deferred by design. | 0 | 0 |
| autocount-ui | 211 | UI | `takeoffcraft.js` bindings for Auto count (box symbol, render, crop template, match at angles, review, add). Engines ported: `matcher.rs`, `matchbox.rs`; egui `studio/ui-egui/src/autocount.rs` (FLOOR/THRESHOLD, raster/template/review, one undo step). | `mountAutoCount` browser UI. | 0 | 0 |
| draft-ui | 209 | UI | `takeoffcraft.js` 8 bindings for sheet-view drafting/checking (arc asks, back-out convex, scale checks, check results). Egui `studio/ui-egui/src/takeofftools.rs` + `takeoffedit.rs`; engines `arcs.rs`, `arcmethods.rs`, `geom.rs` ported. | `mountDraft` browser bindings. | 0 | 0 |
| view3d-ui | 204 | UI | `mountView3d` = 15 bindings for the 3D check view. Ported: `apps/takeoffcraft/takeoff/src/scene3d.rs` (`build_scene`/`build_stack`) + `io-takeoff` `glb.rs`; egui `studio/ui-egui/src/takeoff3d.rs` (view, picks, GLB export). | Browser 3D view bindings replaced by egui. No USD export in `takeoff3d.rs` (see agents). | 0 | 0 |
| bids-ui | 203 | UI | `createBidsUi` dialogs (`sendDialog`, `getPrices`, `requests`, `connected`). Ported: `bids_ui.rs`, `bidsend.rs`, `level.rs`, egui `studio/ui-egui/src/takeoffbids.rs` (packages, Send for bids, get prices, leveling). | Browser dialogs replaced by egui. | 0 | 0 |
| pick-ui | 198 | UI | `mountPick` = 16 bindings for pick/path tools. Ported: `pick_ui.rs` `PathTool` + `pickpath.rs`; egui `studio/ui-egui/src/takeofftools.rs` / `takeoffsnap.rs`. | Browser pointer/pick bindings. | 0 | 0 |
| cadcount-ui | 175 | UI | `openCadCount` = "Count from the drawing" dialog. Ported: `apps/takeoffcraft/takeoff/src/cad_ui.rs` `CountDialog`, `cadcount.rs`, `cadmarks.rs`; egui `studio/ui-egui/src/takeoffcad.rs` (count dialog over retained CAD set, add in one undo step). | Browser dialog replaced by egui. | 0 | 0 |
| clipboard-ui | 165 | UI | `mountClipboard` = copy/cut/paste/duplicate bindings. Ported: `clipboard.rs`; egui `studio/ui-egui/src/takeoffedit.rs` (copy/cut/paste on pointer, paste in place, duplicate). | Browser clipboard bindings. | 0 | 0 |
| sheet-list-ui | 164 | UI | `mountSheetList` = Sheets list (sizes, By size grouping, marks). Ported: `pagesize.rs` (`size_label`, `page_size_rows`) + egui `studio/ui-egui/src/takeofftools.rs` sheet panel / `pdfview.rs`; workbook Page sizes sheet in `export.rs`. | Browser sheet list. | 0 | 0 |
| tools-ui | 151 | UI | `mountTools` = toolbar/tool bindings. Egui `studio/ui-egui/src/takeofftools.rs` (select/draw/circle/arc/deduct/notes/3d/tagqty/cadcount/cadgeom …). | Browser toolbar bindings. | 0 | 0 |
| item-props-ui | 146 | UI | `mountItemProps` = item properties (assembly, conditions, rates, waste). Engines: `model.rs` normal_item/conditions/crew; egui `studio/ui-egui/src/takeoffprops.rs` (item props, components, crew, CSI). | Browser item properties panel. | 0 | 0 |
| files-ui | 131 | UI | `mountFiles` = PDF/file open/import/bundle bindings. Ported: `io-takeoff` `pdfset`/`pdfread`, `bundle_*`; egui `takeofftools.rs` + `pdfview.rs` + native dialogs. | Browser file bindings. | 0 | 0 |
| project-ui | 131 | UI | `mountProject` = project open/save/discard/older-copy bindings. Ported: `model.rs` `project_json`/`read_project`, `takeoffrecover.rs`, native dialogs. `olderCopy` (6 ln, pure, in `model.js`) not ported — counted under model. | Browser project dialog; `olderCopy` missing (counted in model). | 0 | 0 |
| notes-ui | 124 | UI | `mountNotes` = typical groups/notes/markup text bindings. Ported: egui `studio/ui-egui/src/takeoffnotes.rs` (groups, markup tools, note window); note model in `model.rs`. | Browser notes UI. | 0 | 0 |
| cad-geom-ui | 119 | UI | `mountCadGeom` = measure-from-drawing tool bindings. Ported: `cadgeom.rs` (`collect_geometry`, `marks_for`, `totals`), `cad_ui.rs`; egui `studio/ui-egui/src/takeoffcad.rs`. | Browser CAD geometry tool bindings. | 0 | 0 |
| prices-ui | 116 | UI (not in egui) | Page side of price memory dialog; engine ported: `prices.rs` (`keyOf`, `record_job`, `stats_of`, `find`, `plan`, forget/clear). No Prices panel found in `studio/ui-egui/src/takeoff*.rs`; docs K.3 "Open: the Prices panel". | `mountPrices` browser dialog; egui panel not built (UI work, not counted). | 0 | 0 |
| select-ui | 98 | UI | `mountSelect` = selection panel bindings. Ported: egui `studio/ui-egui/src/takeoffprops.rs` / `takeoffedit.rs` selection state and mark panel. | Browser selection panel. | 0 | 0 |
| arc-mode-ui | 92 | UI | `mountArcMode` = sheet bar Arc method box + ten-method tool. Ported: `arcmethods.rs`, `arcs.rs`, `markuparc` `tkarc`; egui `studio/ui-egui/src/takeofftools.rs` arc tool/prompts. | Browser arc-mode UI. | 0 | 0 |
| live-crypto | 87 | PORTED | Shared Live crypto ported in `studio/live/src/crypto.rs` (`random`, `new_code`, `parse_link_secret`, `JoinerHandshake`/`HostHandshake` over `spake2`, `seal`/`open`/`rekey`/exporter, X25519/HKDF/ChaCha), `studio/live/src/classroom.rs`, `studio/live/src/assertion.rs`, `apps/markupcraft/markup/src/live_crypto.rs` (`new_link_secret_from`, `parse_code`, `room_tag`, `verify_assertion`). JS `spakeStart`/`spakeFinish`/`joinerHandshake`/`hostHandshake`/`newLinkSecret` map to these under different names. | None. | 0 | 0 |
| carbon-ui | 84 | UI | `mountCarbon` = Carbon and 5D price dialog. Engines: `carbon.rs`, `carbon_factors.rs` (`calc_carbon`, `price_rows`, table json/csv); egui `studio/ui-egui/src/takeoffcarbon.rs` (dialog, factor table import, item links). | Browser carbon dialog. | 0 | 0 |
| model | 81 | PARTIAL | Mostly ported in `apps/takeoffcraft/takeoff/src/model.rs`: mark_extras/read_extras, normal_item, read_project, measure_mark, quantities, estimate, item_vars, Backouts, given/fixed/conds inline. Missing 0.10 BK.11/BK.42 wall face: `MARK_EXTRAS` lacks `opens`/`junc`, read_extras has no opens/junc validation, measure_mark has no openSqft/openN/openKeptSqft/juncSqft/headSqft, Tot has no such fields, quantities/item_vars/estimate ignore openings and use `length*height` with `wallArea {value,unit}` only. Glue not ported: wallArea, readMethod, methodOf, wallRule, methodNote (`methods.rs` has clean_method/read_method_file/find_method/default_method/method_rule/method_line but nothing wires them in), olderCopy (`ids.rs narrow_ids` has no caller), varHelp; export rowNote also lacks the wall fields. | Missing: openings/junctions/opening-head wall-area chain (wallArea 5 + integration ~29), measurement-method glue readMethod/methodOf/wallRule/methodNote (21), olderCopy (6), helpers/validators (~5). | 70 | 1 |
| scales-ui | 68 | UI | `mountScales` = rescale/set-scale dialog. Ported: `units.rs` (`scaleRecord`/`matchPreset`/`presetFtPerUnit`/`describeScale`), egui `studio/ui-egui/src/takeoffprops.rs` / `takeoffedit.rs` scale dialog, 1:75/1:150 presets. | Browser scale dialog. | 0 | 0 |
| tagqty-ui | 55 | UI | Page side of Tag schedule. Ported: `tagqty.rs` Picker + build, egui `studio/ui-egui/src/takeofftagqty.rs` (CSV, columns, preview, Add via fixedqty). | Browser tag schedule dialog. | 0 | 0 |
| handoff | 52 | UI | Browser cross-tab handoff via IndexedDB (`newHandoffId`, `handoffParam`, `openDb`/`tx`, `sendHandoff`/`putHandoff`/`takeHandoff`, `cleanMeta`, `sweep`). Shared shell copy (bimcraft canonical). Native app opens files directly; no IndexedDB or `?handoff=` URL. | Browser platform glue; no counterpart needed. | 0 | 0 |
| live-client | 51 | PORTED | Core ported in `studio/live/src/client.rs` (`Client`: edit/pending/resend/hello/receive, op records, revs/version conditions) + `ws.rs` transport + `envelope`/`msgpack`; browser glue `webSocketTransport`/`pageInvite`/`joinPageInvite` replaced by egui `live.rs` invite/join + studio/live; `assistantAdapter` unused. | None (browser URL/WebSocket glue replaced). | 0 | 0 |
| snap-index-ui | 51 | UI | `mountSnapIndex` = snap index bindings. Ported: `snap.rs` `SnapIndex` + io-takeoff `page_linework`; egui `studio/ui-egui/src/takeoffsnap.rs` (SnapIndex per sheet). | Browser snap bindings. | 0 | 0 |
| sheet-nav-ui | 50 | UI | `mountSheetNav` = sheet navigation (previous/next page). Ported: egui `studio/ui-egui/src/takeofftools.rs` / `pdfview.rs` sheet switching. | Browser sheet navigation. | 0 | 0 |
| act-ui | 46 | UI | `mountActions` = undo/redo/select actions and messages. Ported: model `Takeoff` undo, egui `studio/ui-egui/src/takeofftools.rs` (undo/redo/select). | Browser action bindings. | 0 | 0 |

## Modules dominated by a single `mount*` / `create*` / `attach*` function

| module | function | lines | share of unmatched | reading |
|---|---|---:|---:|---|
| host | `createControlRelay` 444 + `makeControl` 426 + `createDispatcher` 260 | 1130 | 40% | shared shell; replaced by `studio/mcp/src/live.rs`, `rpc.rs`, `cadcraft/control.rs` |
| addons | `ownDataHost` | 1475 | 79% | out of scope (owner decision) |
| live-classroom | `attachClassroom` | 450 | 77% | UI glue; controller/crypto ported |
| dialogs-ui | `mountDialogs` | 418 | 100% | UI; egui `takeoffbids.rs`/`takeoffprops.rs` |
| learn-ui | `mountLearn` | 350 | 100% | UI; no egui Learn dialog yet |
| live | `createLive` | 263 | 82% | PORTED in `takeofflive.rs` (false gap) |
| agents | `installAgents` | 177 | 56% | real gap: 18 of 24 tools not in MCP |
| countall-ui | `mountCountAll` | 289 | 97% | UI; no egui Count everything panel found |
| live-presence | `attachPresence` | 243 | 89% | UI glue; pure helpers ported |
| live-follow | `attachFollow` | 243 | 90% | UI glue; pure helpers ported |
| overlay-ui | `mountOverlay` | 251 | 100% | UI |
| autocount-ui | `mountAutoCount` | 211 | 100% | UI; egui `autocount.rs` |
| draft-ui | `mountDraft` | 209 | 100% | UI |
| view3d-ui | `mountView3d` | 204 | 100% | UI; egui `takeoff3d.rs` |
| bids-ui | `createBidsUi` (3 fns) | 203 | 99% | UI; egui `takeoffbids.rs` |
| pick-ui | `mountPick` | 198 | 100% | UI |
| cadcount-ui | `openCadCount` | 175 | 100% | UI; egui `takeoffcad.rs` |
| clipboard-ui | `mountClipboard` | 165 | 100% | UI; egui `takeoffedit.rs` |
| sheet-list-ui | `mountSheetList` | 164 | 100% | UI |
| tools-ui | `mountTools` | 151 | 100% | UI |
| item-props-ui | `mountItemProps` | 146 | 100% | UI; egui `takeoffprops.rs` |
| files-ui | `mountFiles` | 131 | 100% | UI |
| project-ui | `mountProject` | 131 | 100% | UI |
| notes-ui | `mountNotes` | 124 | 100% | UI; egui `takeoffnotes.rs` |
| cad-geom-ui | `mountCadGeom` | 119 | 100% | UI; egui `takeoffcad.rs` |
| prices-ui | `mountPrices` | 116 | 100% | UI; no egui Prices panel yet |
| select-ui | `mountSelect` | 98 | 100% | UI |
| arc-mode-ui | `mountArcMode` | 92 | 100% | UI |
| scales-ui | `mountScales` | 68 | 100% | UI |
| tagqty-ui | `mountTagQty` | 55 | 100% | UI; egui `takeofftagqty.rs` |
| snap-index-ui | `mountSnapIndex` | 51 | 100% | UI; egui `takeoffsnap.rs` |
| sheet-nav-ui | `mountSheetNav` | 50 | 100% | UI |
| act-ui | `mountActions` | 46 | 100% | UI |
| hosted-client | `createHostedClient` | 179 | 84% | shared shell; deferred by docs |

## Work not counted in `genuine_lines` (so the slice plan is not understated)

1. **egui UI for panels that have no egui counterpart yet** — `countall-ui` (`mountCountAll` 289), `learn-ui`
   (`mountLearn` 350), `prices-ui` (`mountPrices` 116); possibly the Library/trade-packs dialogs inside `dialogs-ui`
   (418). Their JS lines are UI, so 0 here, but they are real egui work (~1,200 JS lines / ~3 slices if counted).
2. **Shared shell modules** — `host` 2854, `addons` 1874 (out of scope), `hosted-client` 212 (deferred), `handoff` 52:
   shell-track work, not TakeoffCraft logic.
3. **Live modules** — `live-classroom` 583, `live-presence` 273, `live-follow` 271: shared Studio Live, ported on the
   Rust side (controller/crypto/pure helpers); remaining JS is DOM/three.js attach glue replaced by egui.
4. **Add-ons** (`addons`, upper 1874): owner decision out of scope on this branch; not in `genuine_lines`.

## Adjacent gaps below the cutoff (not in the 41, same features)

| module | unmatched | note |
|---|---:|---|
| rvt-convert | 37 | `convertRevit`/`previewSupport`/`convertInProcess`: the other half of the RVT model-import path (with rvt-reader) |
| modeltakeoff-takeoff | 84 (UI) | RVT/IFC model takeoff mount; rvt-convert and rvt-reader feed it |
| usd-takeoffcraft | 37 | USD export check? (glb.rs is GLB; USD writer only in detailcraft `usd*.rs`) |
| cadset | 33 | `pathsFor`/`defaultReaders`/`yieldTo` (of 322 with 12 matched) |
| units | 32 | `parseOne`/`defaultUnitFor`/`scaleRecord` (of 261, share 0.88) |
| layers-ui, snap-ui, calibrate-ui, estimate-layout-ui | 30–41 | UI bindings (egui counterparts in takeofftools/takeoffprops) |
| undo-report, undo-hook | 29–33 | shared shell undo plumbing |
| dxf-decode | 42 | `unescapeText`/`codepageKey`/`dbcs` of 60 |

## Suggested slice grouping (4 slices, ~400 lines each)

1. **RVT model import** (1 slice, 360 + adjacent rvt-convert 37): full `rvt-reader` (`readRevit`/`readRevitPartial`,
   partial compound file recovery, BasicFileInfo, TransmissionData, preview PNG, checkCompoundFile) + `rvt-convert`.
2. **Assistant tools** (1 slice, 260): the 18 missing MCP tools (marks/items/legend/prices/supply/carbon/cad/usd) and
   the newer fields of `takeoff_estimate`/`takeoff_quantities`; CAD wrappers.
3. **Wall face and measurement method** (1 slice, 70): opens/junction/opening-head chain in model.rs
   (markExtras/readExtras/measureMark/quantities/itemVars/estimate), `wallArea`/`readMethod`/`methodOf`/`wallRule`/
   `methodNote`, `olderCopy`; then export rowNote variants + leveling/sign-off sheets (55, could share or follow).
4. **Export completion** (1 slice, 55): leveling worksheet, sign-off text lines, custom columns, newer rowNote variants.

Total 4 slices. If the shell track counts add-ons (+1,874, 5) or hosted connector (+212, 1), add those there.

## Biggest uncertainties

1. **Wall-face / measurement-method gap depth (model 70).** Name matching marked `measureMark`/`quantities`/`estimate`
   as matched, but the Rust versions predate BK.11/BK.42: openings, junctions and opening-head are absent from the
   model data shape and from `item_vars` (`length*height`, not `wallArea(...).net`). I estimated 70 from the unused
   `methods.rs`/`rules.rs` and the JS deltas; a line-level diff could put it 50–120. Adjacent `export` rowNote changes
   depend on it.
2. **Assistant tool layer size (agents 260).** The engines for the 18 missing tools exist, so the Rust work is tool
   definitions/dispatch and response shaping (smaller line budget than JS 260 in Rust, but the JS line count is the
   requested unit). Whether the port wants all 18 tools (legend, supply, carbon, usd, cad) or only the read ones is a
   product decision; range 130–315.
3. **RVT reader scope (rvt-reader 360).** `docs/forward-port-takeoffcraft-0.14.md` K.14 still lists "RVT reader" open,
   but it was not in the 0.14 slice table and the 0.16.0 plan does not mention it. BimCraft's `rfa.rs` already covers
   the compound reader + PartAtom; how much of `readRevit` the model takeoff actually needs (preview? transmission?
   project info?) is not stated anywhere — full parity is 360, the minimal path (readRevit + partial + BasicFileInfo)
   could be ~250.
4. **UI panels not in egui.** `Count everything` (countall-ui 289), the Learned dialog (learn-ui 350) and the Prices
   panel (prices-ui 116) have no egui counterpart I could find (docs K.5/K.3 still say "Open"). They are UI per the
   instruction and counted 0, but they are real work; if egui UI is counted at JS size add ~755 lines (~2 slices).
   The Library / trade-packs dialogs inside `dialogs-ui` (418) are also not clearly located in egui.
5. **Shared shell boundary.** `host` (2,854) is treated as replaced by native Studio code, but some pieces (assistant
   settings UI, MCP protocol deltas, DOM control relay) are not a 1:1 port; siblings route these to the shell track.
   `addons` (out of scope) and `hosted-client` (deferred web/account feature) are excluded; if the lead counts them
   in TakeoffCraft, add 1,874 + 212 (upper) ≈ 5 slices.

## Lead note (2026-12-24): rvt-reader excluded
`rvt-reader` (and its adjacent `rvt-convert`) is proprietary (CadCraft's own license, not open source; https://getcadcraft.com/library/addons/revit-reader, "License: Proprietary"), and only Richard is allowed to port it. Remove rvt-reader's 360 LN / 1 slice (and rvt-convert 37 LN) from this worklist; the TakeoffCraft in-scope total becomes 385 JS logic lines / 3 slices.
