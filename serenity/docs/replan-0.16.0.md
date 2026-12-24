# Re-planning the remainder against 0.16.0 (2026-12-24)

Status: **plan**. This measures what is left and fixes the slice queue. The per-app hand-checked worklists, the
slice queue and the raw name-match measurements are in [`docs/worklist-0.16/`](worklist-0.16/).

## Why a re-plan

- On 2026-12-23 a review by Richard's agent (function-name matching across JS releases) put the port's alignment at
  ~0.10 (54% of pure-logic lines name-matched), falling to ~45% at 0.16.0; JS pure logic grew ~20,500 lines from
  0.10 to 0.16 while matched Rust logic grew ~6,000. Its limits were its own: name-based, top-level functions only,
  no behaviour proof.
- **The Rust port has advanced too.** Since that review, 0.14 suite merges (PR #2 and PR #3) and the 0.16.0
  forward-port slices (FP16.1, FP16.10-12, FP16.20-23, FP16.30-32, FP16.50, FP16.90-91, REPO.15/16) are on `main`
  (`bd6d3027`), workspace version 0.16.0. The measurement below runs against that `main`, so it credits all of it.
  The earlier "slices left" tables described only the chosen 0.14/0.15/0.16 work, not the whole 0.10→0.16 gap.
- The owner (ddbconsultant) merged 0.14 and suggested rebasing; MarkupCraft and TakeoffCraft were at 0.14 when
  looked at.

## How much work: measured

Method (`worklist-0.16/measure.py`, raw rows in `worklist-0.16/measurements-0.16.json`):

1. For each app, take the top-level `app/*.js` modules at `<app>-v0.16.0` (GitHub tags).
2. Extract module-level functions with their line spans (function declarations and top-level `const` arrows).
3. Convert camelCase to snake_case and look for a Rust `fn` of that name anywhere in the tree at `main`
   (`apps/`, `lib/`, `studio/`); report matched / unmatched lines per module.
4. Split likely browser-UI modules out by DOM/canvas/WebGL marker density.
5. Hand-check the top modules per app against the Rust tree (worklist files): classify PORTED / PARTIAL / ABSENT /
   UI, grep for the command names the JS installs (`def("NAME"`, uppercase tokens) and the feature keywords, and
   estimate the **genuine** remaining JS logic lines.

Name matching over- and under-counts, and the hand-check corrects both directions. Confirmed examples: CadCraft
`pcommands` (467 unmatched lines = one `installParametric`; all 9 commands are ported in `cmd/param.rs`),
`layertools`, `commands3d`, `walk`, `geom` and `hatch-gradient` are ported under command names; conversely
`tables`/`tables-cad`/`classes`/`fields-cad` had false "matches" from unrelated same-named helpers and are genuinely
absent. So the hand-checked totals are the planning numbers; the raw numbers are the upper bound.

### Measured state (JS 0.16.0 vs Rust main `bd6d3027`)

| App | Logic lines | Name-matched | Share | Unmatched (upper bound) | Genuine remaining (hand-check) | Slices @ ~400 ln |
|---|---:|---:|---:|---:|---:|---:|
| CadCraft | 65,317 | 33,055 | 50.6% | 32,262 | 10,743 (8,869 without add-ons) | 39 (34) |
| ModelCraft | 31,922 | 15,938 | 49.9% | 15,984 | 6,144 | 28 |
| BimCraft | 113,407 | 36,315 | 32.0% | 77,092 | 10,103 | 37 |
| CivilCraft | 42,704 | 22,683 | 53.1% | 20,021 | 5,377 | 22 |
| DetailCraft | 14,363 | 8,983 | 62.5% | 5,380 | 3,471 | 22 |
| PartCraft | 141,026 | 44,712 | 31.7% | 96,314 | 16,443 | 46 |
| MarkupCraft | 12,617 | 5,920 | 46.9% | 6,697 | 2,649 | 15 |
| TakeoffCraft | 13,179 | 8,050 | 61.1% | 5,129 | 385 | 3 |
| **Total** | **434,535** | **175,656** | **40.4%** | **258,879** | **55,315** | **212** |

Alignment by release (name-matched share at 0.12.1 / 0.14.0 / 0.16.0), where measured:
CadCraft 53.0% / 53.0% / 50.6%; ModelCraft 56.3% / 54.7% / 49.9%; BimCraft 38.3% / 36.8% / 32.0%; CivilCraft
57.8% / 56.2% / 53.1%; DetailCraft – / 69.0% / 62.5%; PartCraft – / 35.7% / 31.7%; MarkupCraft – / 48.4% /
46.9%; TakeoffCraft – / 60.8% / 61.1%. Every app except TakeoffCraft (flat) matches an earlier release better than
0.16.0, i.e. the port is a baseline plus chosen slices everywhere, but the drop from 0.14 to 0.16 is only a few points.

**Total in scope: ~55,315 JS logic lines → 212 slices of ~400 lines** (or ~53,441 / 207 without CadCraft's
add-on runtime; see exclusions).

### Per-app hand-check summaries

- **CadCraft** (42 modules inspected, 21,939 unmatched lines). Genuine 10,743 / 39 slices. Largest: addons 1,874
  (5), diagram 716 (2), metafile 643 (2), ole 462 (2), libitem 450 (2), arrays 440 (2), pdf-vector 413 (2),
  walls-cmd 360 (1), plot 350 (1), drawing-content 342 (1), tables 330 (1), dyn-eval 320 (1), pdfunder 298 (1),
  tables-cad 285 (1), commands 280 (1), pdfimport-plus 280 (1), draft-small 271 (1), geodwg 266 (1), classes 256
  (1), hatch-gradient 240, fields 230, acis 200, bomzones 200, pdfimport-curves 200, geom 300. False negatives
  (PORTED): pcommands, layertools, commands3d, agents/MCP, live, live-classroom, host. Uncertain: addons
  (owner-gated); geom 150-450; maplayers 0-690; libitem 300-450.
- **ModelCraft** (38 inspected, 16,847 unmatched). Genuine 6,144 / 28 slices. print-split 843 (3), model 360,
  block-build 347, channel-route 308, usd-modelcraft 274, mold-solid 252, lamp-solid 237, photo-match 229,
  scatter-copies 227, comp-attrs 222, agents 215, openings 205, infer 200, render-tools 197, support-rib 197,
  scale-zones 196, four-views 191, shapes-shelf-nametag 190, print-hollow 188, mesh-parts 182, sheet-notes 174,
  picture-solid 156, shapes-shelf-brick 156, component-kinds 146, render-mc 180, io 72. PORTED: live, live-state,
  live-classroom, clipboard, file conversions. `installAgents` is a genuine gap (only the 0.5 tools in
  `studio/mcp/src/modelcraft.rs`). Uncertainty: unmeasured engines behind UI (shading/doc, editor, mtlx, paint,
  texbake, library, photo-material, mesh/uv editor, anim), add-ons ~1,100 real lines if in scope.
- **BimCraft** (55 inspected, 33,683 unmatched). Genuine 10,103 / 37 slices. Genuinely behind: only 76 of 828
  logic modules have a same-stem Rust file, 177 match 0%. Absent: family-model 773, family-edit 623, drafting 579,
  family-ops 570, analysis-bim 516, wall-shape 464, cost5d 445, analytical-ifc 442, views-model 428, wall-adopt
  414, pdf-vector 413, elec-circuits 390, fbx-write 348, place-agents 327, plan-annos 318, elev-edit 314,
  model-trace 309, mep-calc 300, agents 480. Partial: libitem ~370, model-ops ~280, res-stair ~200,
  model-openings ~330, render-bim ~150, res-sheets ~320. PORTED: ifc-edit, mep engines. Uncertainty: 28
  UI/shell modules (~22.6k unmatched) are counted 0, but there is no egui counterpart for the family editor,
  drafting, views, annotations, elevation edit, wall shape, MEP panel, etc.; if UI parity is in scope this is
  much more work.
- **CivilCraft** (41 inspected, 18,417 unmatched). Genuine 5,377 / 22 slices. ABSENT: geotech 376 (440 real),
  eg-agent 323, ifc-civil-model 310, erosion 270, site3d-landscape 230, ifc-civil-corridors 224, river-structures
  221, measure-tools 219, river-solve 216, drawing-arcs 215, ifc-native 215, featureline-pi 212, ifc-civil 211,
  river 211, asbuilt 210, detention 189, parcel-styles 180. PARTIAL: landxml ~700 (2), parcels ~330, civil-agent
  ~185, site3d ~130. UI not ported: drawing-ui, eg-ui, geo-ui, plan-tables-ui, solar-ui (and their backends
  drawing/geo-run/plan-tables/earthwork/route/progress/site-sources are below the cutoff).
- **DetailCraft** (46 inspected, 12,930 unmatched). Genuine 3,471 / 22 slices = domain logic 1,419 (10) + missing
  egui panels 2,052 (12). agents ~266 (12 of 33 tools in `agents.rs`; 21 missing), weld-list 190, foundation 183,
  drawings ~170, corbel 130, autopilot 124, prep 102, ifc-outline 97, nest-splice 97, model ~60. Missing panels:
  rc-ui 438 (+`rc/sheets.js`), plate-ui 263, plant-ui 259, foundation-ui 240, erection-ui 168, weld-ui 160,
  viewports-four 146, prep-ui 105, free-ui 102, joint-check-ui 87, conn-templates-ui 84.
- **PartCraft** (32 inspected, 35,186 unmatched). Genuine 16,443 / 46 slices. Genuinely behind, not a matching
  artefact: `part.rs` `TYPES` has 47 of ~86 feature types; no CAM, CraftScript, OCCT, tet mesher, hardware,
  sheet-metal builder, SolidWorks macro, Illustrate, drawing multi-sheet/view model. ABSENT: ws-manufacture 2,280
  (6), sheet-mesh 1,728 (5), hardware 1,103 (3), cam-paths 1,077 (3), swmacro 786 (2), ws-script 774 (2),
  cs-lib-linalg 767 (2), ws-illustrate 753 (2), brep 752 (2), tetmesh 741 (2), brep-bodies 686 (2), gear-math 671
  (2), hardware-mesh 615 (2). PARTIAL: drawing 900, form 1,080, viewcube 800, print-split 930. UI modules not in
  egui: drawing-views-ui 1,013, drawing-items-ui 986, drawing-dims-ui 739, asm-place-ui 888, sheet-ui 678 (~4,286
  lines, not counted). Excluded as out of scope: addons 1,874.
- **MarkupCraft** (42 inspected, 13,437 unmatched). Genuine 2,649 / 15 slices (a floor). Page content tool (0.6
  DF.14) 1,777 (7): base-content 561, base-edit 344, base-lex 178, base-fonts 155, base-ui 539. Then pages
  replacePages family 118 (1), copy-area tool UI 232 (1), notes-ui 110 (1), notes-tab tools UI 155 (1),
  pointer touch 90 (1), layers panel 79 (1), new-blank dialog 68 (1), save-clean-copy UI 20 (1). Logic only
  (UI = 0): 1,356 lines / 6 slices. Tail (79 modules, 1,044 unmatched) spot-checks add ~200 / ~1 slice.
- **TakeoffCraft** (41 inspected, 12,010 unmatched). Genuine 385 / 3 slices (rvt-reader excluded, below):
  agents 260 (18 of 24 tools missing in `studio/mcp/src/takeoff.rs`), model 70 (0.10 BK.11/BK.42 wall-area /
  openSqft details), export 55 (leveling sheet, sign-off, custom columns, rowNote variants). PORTED: live,
  live-crypto, live-client. UI modules not in egui: countall-ui, learn-ui, prices-ui (~755 lines).

### Excluded, owner-gated or not measured

- **Proprietary, ported by Richard only:** `rvt-reader` (BimCraft 320 ln / 1 slice, TakeoffCraft 360 ln /
  1 slice) and its adjacent `rvt-convert` (37 ln) are **excluded from our queue**.
  https://getcadcraft.com/library/addons/revit-reader lists "License: Proprietary (CadCraft's own license, not open
  source)". The queue totals above already exclude them.
- **Add-ons:** out of scope by owner decision in the other apps' worklists (`addons.js` is a shared shell copy);
  CadCraft's `addons` 1,874 ln / 5 slices is flagged owner-gated and shown separately (in the 55,315 total, not
  in the 53,441).
- **Shared shell** (`host`, `hosted-client`, `live-classroom`, `live-presence`, `live-follow`): counted 0 and
  routed to the shell track (native host adapter / Studio relay). The browser pieces are replaced by egui/native
  dialogs and the control relay.
- **UI without an egui counterpart** is not in the genuine totals except DetailCraft and the MarkupCraft UI rows:
  PartCraft ~4,286, TakeoffCraft ~755, CivilCraft five modules, BimCraft ~22.6k uninspected UI. If UI parity is in
  scope, add UI slices on top.
- **Not in the top-module measurement:** the 0.15.0/0.16.0 "Left for later" items without a matching top-level
  module (PASTESPEC/system clipboard, REVIEWLINK/embed/hosted connector/trusted folders/support folder, CARDTEXT/gltext,
  sheet in its own window, light viewer, screen tour, TXTRECOVER, MLEDIT, rulers and guides, blend modes/clipping
  masks, SVG/.ai export, WKT, several linked drawings, the new dialogs, the six missing commands, etc.), and the
  other seven apps' 0.15/0.16 "Left for later". Some of these appear in worklists as modules (`pdfimport-plus`,
  `pdfimport-curves`, `screen-tour-stops`, `gltext` is outside the top cut) but not all.
- **Roadmap SP items** still open from the roadmap pass: SP.2 (ribbon tabs), SP.13 (five findings), SP.14
  (dialogs/panels), SP.15 remainder, SP.17 (gui-shim), SP.7/SP.16 QA, owner-gated SP.4/SP.8/SP.11/SP.9.

## Slice queue and even split

- `docs/worklist-0.16/slice-queue.md` (and `.json`) lists **212 slices** with ids `CAD-`, `MOC-`, `BIM-`, `CIV-`,
  `DET-`, `PAR-`, `MRK-`, `TAK-`, each row: module, slice k/n, estimated lines, class (ABSENT/PARTIAL), feature.
  A slice is one module (or a coherent part of a module) of ~400 JS logic lines; per-module ceil is kept so each
  module is a sliceable unit.
- **Suggested agent split** (8 workers, rebase on `main` first):
  - One app lead per app: CadCraft 34 slices (39 with add-ons), ModelCraft 28, BimCraft 37, CivilCraft 22,
    DetailCraft 22, PartCraft 46, MarkupCraft 15, TakeoffCraft 3. The four big apps (PartCraft 46, CadCraft 34-39,
    BimCraft 37, ModelCraft 28) get a second worker each, taking alternate slices of that app's queue; the three
    smallest apps' leads (TakeoffCraft 3, MarkupCraft 15, DetailCraft 22, CivilCraft 22) take borrowed slices from
    PartCraft/BimCraft/CadCraft when their own queue ends, so the 207 in-scope slices divide to ~26 per worker.
  - Wave 1 (one slice per app, in parallel): `CAD-001` diagram, `MOC-001` print-split, `BIM-001` family-model,
    `CIV-001` landxml, `DET-001` agents, `PAR-001` ws-manufacture, `MRK-001` base-content, `TAK-001` agents.
  - Each slice is an independent agent with its own worktree/branch off `main` (or an app branch continuing from
    the previous slice), disjoint files, merged after its gate passes.

## Rules for every slice (same as the forward-ports)

- The reference is the 0.16.0 module, read as source; expected values in tests come from running its modules under
  `node` and from its own tests. Pin behaviour with ported tests/golden files before/with the Rust code.
- A command exists in the engine with `params` documentation, an `enabled` reason and a test; the UI row is data
  from the command table.
- Update `docs/gaps.md` "Against 0.16.0" and the plan table for the slice; list what is left open honestly.
- One commit per task id (use the slice id, e.g. `GAP16.CAD.001`), no trailers; `cargo xtask ci` (and the
  per-crate tests) green; SerenityOS build keeps building.
- Run tests under `LANG=C LC_ALL=C` (the locale note in `docs/gaps.md`).

## Open questions for the owner

1. Is the add-on runtime (`addons`, 1,874 lines / 5 slices) in scope for CadCraft, or out of scope like the other
   apps?
2. Is egui UI parity in scope for the modules where there is no egui counterpart (BimCraft ~22.6k uninspected,
   PartCraft ~4,286, TakeoffCraft ~755, CivilCraft five modules)? If yes, add a UI track sized from those lists.
3. Do the seven apps' 0.15/0.16 "Left for later" items get their own forward-port docs, or are they folded into
   this gap pass?
4. First wave: start with the one-slice-per-app wave above, or pick a different starting slice per app?

## Launch record (2026-12-24)

Defaults used while the owner's answers to the open questions are pending: CadCraft add-ons are **out of scope** (like
the other apps), and the missing-egui UI track is **later** (engine/command slices first).

Wave 1 launched, one slice per app, each in its own worktree off `main` (`bd6d3027`):

| Slice | App | Module | Slice | Branch | Worktree |
|---|---|---|---|---|---|
| CAD-006 | CadCraft | diagram | 1/2 | `slice/w16-cad006-diagram` | `wt/w16-cad006` |
| MOC-001 | ModelCraft | print-split | 1/3 | `slice/w16-moc001-print-split` | `wt/w16-moc001` |
| BIM-001 | BimCraft | family-model | 1/2 | `slice/w16-bim001-family-model` | `wt/w16-bim001` |
| CIV-001 | CivilCraft | landxml | 1/2 | `slice/w16-civ001-landxml` | `wt/w16-civ001` |
| DET-003 | DetailCraft | agents | 1/1 | `slice/w16-det003-agents` | `wt/w16-det003` |
| PAR-001 | PartCraft | ws-manufacture | 1/6 | `slice/w16-par001-ws-manufacture` | `wt/w16-par001` |
| MRK-001 | MarkupCraft | base-content | 1/2 | `slice/w16-mrk001-base-content` | `wt/w16-mrk001` |
| TAK-001 | TakeoffCraft | agents | 1/1 | `slice/w16-tak001-agents` | `wt/w16-tak001` |

Each slice agent: implements its slice from the 0.16.0 JS reference with `node`-derived expected values, updates
`docs/gaps.md` and the plan row, runs fmt/clippy/tests for the touched crates, commits once (`<SLICE-ID>: ...`), and
reports what remains for the next slice. Branches are merged into an integration branch and gated with
`cargo xtask ci` (plus the SerenityOS suite where affected).

## Wave 1 landed (2026-12-24)

| Slice | Module | Commit | Notes |
|---|---|---|---|
| CAD-006 | diagram 1/2 | `ec8c2ce4` | graph model + mermaid/sequence/D2/PlantUML/CSV parsers, 52 oracle cases; slice 2/2 open (drawio, layout, entities, DIAGRAM) |
| MOC-001 | print-split 1/3 | `0f596f56` | connector specs, section sampling, bed orientation; slices 2/3-3/3 open |
| BIM-001 | family-model 1/2 | `7dfe6be1` | recipe model, readFamily, evaluateFamily, symbol/script/categories read sides; slice 2/2 open (IFC writing half) |
| CIV-001 | landxml 1/2 | `5c5e81bd` | coordinate-geometry rounding-fit cluster; slice 2/2 open (spirals/cant, PlanFeatures, CircCurve) |
| DET-003 | agents 1/1 | `ac877aea` | all 32 0.16 tools (20 missing added; 3 unwired with honest errors) |
| PAR-001 | ws-manufacture 1/6 | `cec286fe` | cam-tools.js tool-library model + partial cam-holder reader; slices 2/6-6/6 open |
| MRK-001 | base-content 1/2 | `b6dcaa36` | reader half: readPage, editBlocker, base-lex read, base-fonts; slice 2/2 open (writer half) |
| TAK-001 | agents 1/1 | `036ca317` | 18 missing tools, estimate/quantities 0.16 answers, CAD helpers; 7 tools remain unwired (countall legend UI, usd_export, price memory) |

All eight committed on their own branches off `main`; none merged yet (merge/tidy pass is at the end).

**Environment note for the gate:** this host has a faulty logical CPU (5) — every cargo/node run used `taskset --cpu-list
0-4,6-31`; the pinned 1.99.0 rustc ICEs here and 1.99.1 occasionally SIGSEGVs, so slice builds used `RUSTUP_TOOLCHAIN=1.99.1`
with `RUSTFLAGS="-C opt-level=0 -C debuginfo=0"`, `CARGO_INCREMENTAL=0`, `-j 1/2`. The workspace-wide `cargo check`/`cargo
xtask ci` was not completed by any slice; that is the merge/tidy pass's job (run on a healthy core mask / sequentially).

## Wave 2 launched (2026-12-24)

CAD-007 diagram 2/2 · MOC-002 print-split 2/3 · BIM-002 family-model 2/2 · CIV-002 landxml 2/2 · DET-007 weld-list ·
PAR-002 ws-manufacture 2/6 · MRK-002 base-content 2/2 · TAK-002 model — all chained on the Wave-1 branches.

## Wave 2 landed (2026-12-24)

| Slice | Module | Commit | Notes |
|---|---|---|---|
| CAD-007 | diagram 2/2 | `fdb070ac` | draw.io reader, layout, diagramEntities, DIAGRAM command — CadCraft diagram module complete |
| MOC-002 | print-split 2/3 | `4e37f9ef` | splitForPrint core, print-geom, simple connectors; slice 3/3 open (teeth/jigsaw, assembly sheet/zip) |
| BIM-002 | family-model 2/2 | `2c7b0436` | IFC writing half, starters; family-edit/family-ops/UI open |
| CIV-002 | landxml 2/2 | `4e63bd7b` | spirals/cant, PlanFeatures, CircCurve — landxml module complete |
| DET-007 | weld-list 1/1 | `77437b11` | weld QC/list, spot welds/CSV, plate snap; weld-ui and model-edit wiring open |
| PAR-002 | ws-manufacture 2/6 | `42a3c837` | all of cam-holder.js; cam.js/cam-paths/cam-postdef and panels open (3/6-6/6) |
| MRK-002 | base-content 2/2 | `cd9df750` | writer half: edits, applyEdits, appendContent — base-content module complete (base-ui open) |
| TAK-002 | model 1/1 | `51380487` | wall-area openings/junctions/head, method glue, olderCopy — model module complete |

## Wave 3 and beyond (in progress, 2026-12-24)

| Slice | Module | Status | Commit |
|---|---|---|---|
| DET-008 | foundation 1/1 | landed; oracle test needs a re-run after a fix (host crash) | `3ec43347` |
| CIV-003 | geotech 1/1 | landed | `f0c0d7e4` |
| TAK-003 | export 1/1 | landed (TakeoffCraft queue complete: 3/3 slices) | `d04a034a` |
| MOC-003 | print-split 3/3 | in progress (checkpoint) | `85e79348` |
| CAD-008 | metafile 1/2 | in progress | |
| PAR-003 | ws-manufacture 3/6 | in progress | |
| MRK-005 | base-edit 1/1 | in progress (base-ui skipped as UI) | |
| BIM-003 | family-edit 1/2 | in progress | |
| DET-009 | drawings 1/1 | in progress | |

Still open after these: the remainder of the 212-slice queue (CadCraft metafile 2/2, ole, libitem, arrays, pdf-vector,
tables, dyn-eval, ...; ModelCraft from model 1/1 on; BimCraft drafting/family-ops/analysis...; CivilCraft parcels,
eg-agent, IFC civil family, erosion, ...; PartCraft ws-manufacture 4/6-6/6, sheet-mesh, hardware, cam-paths, ...;
MarkupCraft base-lex, pages, UI track; DetailCraft corbel/autopilot/UI; TakeoffCraft UI track). The merge/tidy pass is
at the very end, after the slice work.

**Host note:** the machine is thermally marginal today (logical CPU 5 and other cores fault at low load; the whole user
session died several times). Work is resumed after each harness restart from the worktrees on disk. CPU 5 carries a real
single-thread compute load during slice work (per owner guidance); builds run under `taskset --cpu-list 0-4,6-31`,
`RUSTUP_TOOLCHAIN=1.99.1`, `-j 1/2`, `-C opt-level=0 -C debuginfo=0`, `CARGO_INCREMENTAL=0`.
