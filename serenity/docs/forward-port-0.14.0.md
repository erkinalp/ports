# Forward-porting to CadCraft 0.14.0

Status: **the chosen slices have landed, each with ported tests; the workspace version is 0.14.0 since 2026-12-11
(FP14.90).** The table under "Slice plan" says what is in. This is a forward-port of chosen slices, as the 0.12.1 one
was: the commands ask on the command line, none of 0.14.0's new dialogs and panels is built, and what each slice leaves
open is in `docs/gaps.md` ("Against 0.14.0").

## What 0.14.0 is, and where it lives

- Release `cadcraft-v0.14.0` in **getcadcraft/cadcraft** (tag at `0265b5b`, published 2026-12-11); the desktop build
  ships inside CadCraft Studio (`studio-v0.14.0` in getcadcraft/studio). The release before it was `cadcraft-v0.13.0`
  (2026-12-06). This port's last forward-port stopped at `cadcraft-v0.12.1` (`docs/forward-port-0.12.1.md`).
- The reference is the JavaScript application at the tag, read as source (it is ours): `app/*.js`, its tests
  (`tests/bin/test-cadcraft*.mjs`) and its English catalog (`app/lang/en.json`).

## The measured delta (0.12.1 → 0.14.0, `app/`)

| | 0.12.1 | 0.14.0 |
|---|---:|---:|
| top-level modules in `app/` | 469 | 577 (108 new, 17,746 lines) |
| existing modules changed | | 183 (+9,552 / −2,112 lines) |
| `def('NAME')` command names | 400 | 432 |
| keys in `app/lang/en.json` | 11,430 | 13,814 (2,384 new, 140 changed) |

Some new commands register through `commandRegistry` without a literal `def('NAME')` (TCIRCLE, WIPEOUT, STANDARDS,
CHECKSTANDARDS), so the count of names understates the new commands.

Where this tree stood before the work: `apps/cadcraft/engine` registers 209 command names, 170 of which are among 0.12.1's
400. The 0.12.1 forward-port brought ten chosen slices forward, not the whole release; this one does the same for 0.14.0.
A command of 0.13 or 0.14 that needs a part of 0.12.1 this tree never got is listed as open, with the part it waits for.

## The words

`assets/lang/cadcraft/0.14.0/en.json` holds every key 0.14.0's English catalog adds to 0.12.1's (2,384, texts
unchanged), and the few older keys the commands brought forward need in 0.14.0's wording, laid over the 0.5 and 0.12.1 files at run time (`cc_ui_egui::lang::CADCRAFT_0140`, the SerenityOS host's
`serenity_lang`). A text that changed between the releases is taken only when the command it belongs to is brought forward, so a
prompt never offers an option the command does not have. Taken so far: `cmd.polygon.regular_polygon`,
`cmd.vplayer.help`, and four keys of 0.12's COPY Array that the 0.12.1 file did not carry (`editdepth.copy.*`).

## Slice plan

Order is by how much stands on its own in the engine. Each slice: the model module ported function for function, the
command with the reference's prompts, ported tests, then its row here and in `docs/gaps.md`.

| # | Slice | 0.14.0 modules | State |
|---|---|---|---|
| T1 | **Drawing tools**: ready outlines, QR code, frames round text, chamfer note, box with finger joints | `outlines*.js`, `qr-*.js`, `tcircle-cmd.js`, `chamfernote*.js`, `boxjoint*.js` | **landed** (FP14.10–14): READYOUTLINE, QRCODE, TCIRCLE, CHAMFERNOTE, BOXJOINT; 45 unit and 21 end-to-end tests |
| T2 | **Layers**: translate layers, layer walk, layers by kind of object, linetype files and `-LINETYPE`, filters inside filters | `laytrans*.js`, `laywalk.js`, `kind-layers.js`, `lin-file.js`, `layerfilters.js` | **landed** (FP14.20–25): LAYTRANS, LAYWALK / LAYWALKSEL, KINDLAYER, `.lin` files and -LINETYPE, filters inside filters; 47 tests |
| T3 | **Selection sets and clean-up**: named selection sets, `-QSELECT`, geometry clean-up | `selsets*.js`, `geomclean*.js` | **landed** (FP14.30–34): SELECTIONSET, -QSELECT and Q at Select objects, CLEANUP, the sets kept in DXF and DWG; 56 tests |
| T4 | **Dimensions**: rebuild dimensions from loose lines, DIMBREAK Auto at text and leaders | `dim-rebuild*.js`, `dims-ors.js` | **landed** (FP14.40–43): DIMBREAK Auto at text, DIMREBUILD (the finder and the command line); 21 unit and 11 end-to-end tests |
| T5 | **Layouts and viewports**: hide in viewport, per-viewport layer overrides, MODEL, NEWLAYOUT, wipeouts | `vphide*.js`, `vplayer-ovr.js`, `space-toggle.js`, `wipeout*.js` | **landed** (FP14.50–59) as far as the model, the commands and the plot: WIPEOUT, VPHIDE / VPSHOW, VPLAYER overrides, MODEL, NEWLAYOUT, the model / paper switch rule; 40 tests. A wipeout is not painted yet |
| T6 | **Files**: SVG import, HTML page out, backup files, compare with a file | `svgread.js`, `svgin*.js`, `htmlpage.js`, `backup*.js`, `compare-file.js` | **landed in part** (FP14.60–64): the SVG reader and SVGIN (no window hands it a file yet; Bezier curves left out), backup files read by content and the keep-a-backup rules, the web page export's model. Open: HTMLOUT itself, compare with a file |
| T7 | **Changed commands**: POLYGON by edge and as a star, COPY at a typed spacing, point filters, deferred perpendicular | `commands.js`, `geom.js` | **landed in part** (FP14.70): POLYGON Edge and Star with the level bottom side, COPY Array / Measure / Divide. Open: point filters, TT and TRACKING, the deferred perpendicular, OFFSET Both |
| T8 | **Interface**: the 0.14 ribbon tabs and tool drawings, the new panels (tool palettes, linetype manager, standards, selection sets) | `input-cadcraft.js`, `workspace-cadcraft.js`, `*-ui.js` | **landed in part** (FP14.80, FP14.81): the new commands on the toolbar, the menus and both ribbon styles. Open: every new panel and dialog |
| T9 | **Studio's start screen** (asked for on the day, after the plan was written): the 0.14.0 hub page's layout and its update status | `studio` repository: `hub/index.html`, `hub.css`, `hub.js` (tiles, news), `updates.js` | **landed in part** (FP14.94): the page and the update status. Open: all that needs an account, the site or the desktop shell |
| T10 | **The PRO-cad1 layout in every app** (asked for on the day): a drawing opens for editing under the layout; the layout's title bar in all eight apps | `workspace-cadcraft.js`, `pro-cad1.ccworkspace.json` ("the same chrome … in every app") | **landed in part** (FP14.96): CadCraft from every way in; the other seven apps have the title bar and a File row, no ribbon tabs of their own |

Not in this plan (their own projects, as in the 0.12.1 plan): the add-ons (`app/addons/`: laser, carving, electrical,
fluid power, Python and Lua scripting), the 22 foreign 2D converters (`app/cvt2d/`), the frame analysis (`app/frame/`),
LISP's new functions, R10/R12 DWG reading, and the other seven apps' own 0.13 and 0.14 changes.

## Rules for every slice

The rules of `docs/forward-port-0.12.1.md` hold unchanged (reference module read as source, behaviour pinned by ported
tests before the Rust lands, a command has `params` documentation, an `enabled` reason and a test, the SerenityOS
programs keep building). One commit per task id, `FP14.<n>`, no trailers.

## Suite integration (2026-12-19)

The seven app 0.14 forward-port branches (MarkupCraft, TakeoffCraft, ModelCraft, BimCraft, CivilCraft, DetailCraft and
PartCraft) are merged on `feat/fp-suite-0.14`; the CadCraft engine slice status above is unchanged. See
[suite-0.14.md](suite-0.14.md) for the merge stack, shared-state resolution, and the current seven-app UI verification
limit.
