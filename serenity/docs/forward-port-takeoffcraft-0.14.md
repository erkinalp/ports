# Forward-porting TakeoffCraft to 0.14.0

Status: started 2026-12-14. The Rust app is complete at 0.5 (`docs/gaps.md` item 7); this plan brings it to the
JavaScript TakeoffCraft 0.14.0 (tag `takeoffcraft-v0.14.0` in `getcadcraft/takeoffcraft`). The measured delta is
in [`other-apps-vs-js.md`](other-apps-vs-js.md): 44 → 262 code files (0.5 → 0.12.1 → 0.14.0) and 41 → 70 English help
topics (+29). The JS release notes are in the reference checkout's `app/help/whats-new.md` (0.12.1) and
`whats-new-0-7.md`, `whats-new-0-9.md` (0.8–0.9), `whats-new-0-10.md`, `whats-new-0-11.md`, `whats-new-0-12.md`.

Reference checkout: `/media/erkinalp/SteamLibrary/work/cadcraft-port/js-apps/takeoffcraft` (0.14.0 working tree;
`takeoffcraft-v0.12.1` and `v0.5.0` tags present for diffs). The JS tests are `tests/bin/test-takeoffcraft*.mjs` and
the shared modules' tests under `tests/lib/`.

The 0.12.1 → 0.14.0 hop is mostly refactoring plus `split-view`; the feature work is 0.5 → 0.12.1 (M.1 below).
The slices follow the release notes, one commit each:

| # | Slice | JS modules | State |
|---|---|---|---|
| K.1 | **Page sizes and paper names** (0.11) — the size model (ISO 216 A/B, ISO 269 C, ANSI, ARCH), the Sheets list's size line and "By size" grouping | `pagesize.js`, `sheet-list-ui.js` | landed 2026-12-14 (FP14.takeoffcraft.1): `cc_takeoff::pagesize` with its 3 tests, the 0.14.0 catalog overlays (1,532 English / 1,441 es-MX keys), TakeoffCraft's Sheets list size line and By size grouping. Open: the Properties/Pages labels and the workbook/report columns |
| K.2 | **Units and display** (0.7/0.9) — unit lists (`unit-table`, `unit-prefs`, `unit-settings`), Show lengths as, weight and temperature units, metric areas, wall area, 1:75 / 1:150 presets | `unit-*.js`, `scales-ui.js`, `lencalc.js`, `areas-ui.js` | planned |
| K.3 | **Price memory** (0.8) — remember rates per saved takeoff, Prices panel, use last/typical, learn from a past takeoff | `prices*.js`, `learn*.js` | landed in part 2026-12-14 (FP14.takeoffcraft.4): `prices.rs` (keyOf, clean, read/write of the store, used_priced, record_job, stats_of, find, plan with skipped units, forget/clear/count), 3 tests with the JS module as oracle. Open: the Prices panel, the use last/typical and price-unpriced actions, learning from a past takeoff (`learn.js`), the project-file storage, the commands |
| K.4 | **Supplier stock** (0.8) — a supplier CSV/XLSX, the check with waste, order list, prices into the Library, Problems | `supply*.js` | landed 2026-12-14 (FP14.takeoffcraft.5, .6): `supply.rs` — file reading (`parse_stock`, `parse_lead`, `read_supply_csv`, `read_supply_rows`), the project-file part (`empty_supply`, `read_supply`, `write_supply`, `add_source`), `needs_of`, `check` (short/late/unknown/unit, unmatched, critical, leadDays), `problems_of` (problems-shape rows for short and late/backorder), `library_prices` (supplier prices into the Library with skipped reasons), 5 tests with the JS module as oracle. Open: the Supply panel, the order list CSV, the project storage and the commands |
| K.5 | **Count everything** (0.8) — legend box, match on every sheet, review, add marks, Learned | `legend.js`, `countall*.js`, `learn*.js` | planned |
| K.6 | **Bids** (0.7) — bid packages, leveling, use a bid as the price, invitations and sealed bids | `bid.js`, `level.js`, `bids-ui.js`, `bidsend.js` | planned |
| K.7 | **CAD takeoff** (0.7) — DWG/DXF as sheets, CAD count, measure from a drawing | `dwg-compile.js`, `dxf-*.js`, `cadcount*.js`, `cadgeom.js`, `cadmarks.js`, `cadpdf.js`, `cadset.js` | landed in part 2026-12-14 (FP14.takeoffcraft.3): `pickpath.rs` (pick a drawing's own linework and measure the whole connected path: chain, gaps, junctions, undo per segment, candidates, loops, path area/length), 2 tests ported from the JS "Pick linework to measure" section. Open: DWG/DXF opening as sheets, the CAD count and set tools, `dwg-compile`/`dxf-*` wiring, the pick tool UI |
| K.8 | **Model takeoff** (0.11) — IFC quantities by category/type/level/material, the 3D check view | `modeltakeoff/*`, `quantities/*`, `ifc/*` (cc-ifc) | planned |
| K.9 | **Quantities and schedules** (0.10) — measurement method, gross/net, bricks/blocks/mortar, finish quantities, schedules, office layouts | `qty-ui.js`, `level.js`, `office-layout`, `quantities/*`, `tables/*` | planned |
| K.10 | **Estimate** (0.10) — missing rates, sign-off, estimate layouts | `estimate-*.js`, `fixedqty.js`, `tagqty*.js` | planned |
| K.11 | **Revisions and changes** — quantity changes, compare, issues | `qchanges*.js`, `compare-ui.js`, `issues-takeoff.js`, `issuelog/*` | landed in part 2026-12-14 (FP14.takeoffcraft.7): `qchanges.rs` — `snapshot_of` (the estimate's lines: qty to 6 decimals, money in cents, rated, owner/cond), `diff` (matched by key and, between files, by name and unit; new/gone/changed/same; diff, pct, money; totals incl. byUnit; hideUnchanged), `clean_qchg` (the record kept in the project file, untrusted data cleaned); 2 tests with the JS module as oracle. Open: the CSV/worksheet/PDF writers (CSV and worksheet rows landed in FP14.takeoffcraft.8: `changes_csv`, `changes_rows`, the word table with overrides and the CSV cell guard), the compare panel and the project storage/commands |
| K.12 | **Arc methods** (0.9) — the ten methods in runs, areas and cut-outs | `arcmethods.js`, `arc-mode-ui.js`, `arcs/*` | landed in part 2026-12-14 (FP14.takeoffcraft.2): `arcs.rs` (lib/arcs: circle3, arc_through, solve, pointer_value, drag, sweep, three_points, end_tangent), `arcmethods.rs` (asks/next_role, finish, preview, click_value, typed_value, handedness) and the 4 tests of the JS "Ten arc methods" section. Open: the sheet bar's Arc method box and the ten-method tool (arc-mode-ui.js), the prompt words in the tool, and runs/areas/cut-outs using it |
| K.13 | **Carbon and 5D prices** — carbon factors and the prices | `carbon*.js` | landed 2026-12-14 (FP14.takeoffcraft.9, .10): `carbon_factors.rs` — the 19 starter rows, `clean_row` (ids/numbers/bounds/text with error codes), `merge_table` (origin starter/edited/yours), `table_json`/`read_table_json`, `table_csv`/`read_table_csv` (guarded cells, line numbers), `match_row` (longest keyword, classes), `norm`, `guard`; `carbon.rs` — `read_carbon`/`write_carbon`/`empty_carbon`, `table_of`, `basis_of`, `in_basis` (wall area and density), `calc_carbon` (lines, left reasons, total, unchecked), `carbon_csv`, `price_rows`, `price_table_json`/`price_table_csv`. 6 tests with the JS module as oracle. Open: the UI panel and the commands |
| K.14 | **Shared shell** — workspace, viewports, undo hook/report, shell mount, wheel pad, pointer/keys/tools/settings UI, my objects, history, bundle, USD, live follow/presence/classroom, path tool, autosave, RVT reader | the shared modules | planned |
| K.15 | **0.14.0 changes** — `split-view` and the 0.12.1 → 0.14.0 diff | the 0.14.0 diff | planned |

Every slice: port the JS tests first, implement the model/commands/UI, add the catalog keys
(`assets/lang/takeoffcraft/0.14.0/en.json` and `es-MX.json`, the keys the 0.14.0 catalogs add to the frozen 0.5
ones, laid over at run time), update `docs/gaps.md`, `ROADMAP.md` and `CHANGELOG.md`, and commit as
`FP14.takeoffcraft.<n>`.
