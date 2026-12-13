# Forward-porting to CadCraft 0.14.2

Status: **the seven slices landed 2026-12-13** (FP142.1–FP142.90; what each leaves open is in `docs/gaps.md`,
"Against 0.14.2"). 0.14.2 is a patch release, so this is a small
forward-port: the slices are what a person using the SerenityOS programs would see, and everything else the patch
changed is listed under "Left for later" instead of being ported. The rules are those of the 0.14.0 forward-port
(`docs/forward-port-0.14.0.md`, `docs/forward-port-0.12.1.md`).

## What 0.14.2 is, and where it lives

- Release `cadcraft-v0.14.2` in **getcadcraft/cadcraft** (tag at `01717f7`, published 2026-12-13); the other seven
  apps and Studio carry the same number (`<app>-v0.14.2`, `studio-v0.14.2` at `c02b985`). The release before it was
  `cadcraft-v0.14.0` (2026-12-11), which is where this port stood.
- The reference is the JavaScript application at the tag, read as source (it is ours): `app/*.js`, the shared shell
  under `devshell/site/`, and the English catalog (`app/lang/en.json`). Expected values in the tests come from running
  the release's modules under `node` on the same input.

## The measured delta (0.14.0 → 0.14.2)

CadCraft, `app/`:

| | 0.14.0 | 0.14.2 |
|---|---:|---:|
| top-level modules in `app/` | 577 | 593 (16 new, 2,364 lines) |
| existing modules changed | | 63 (+1,463 / −240 lines) |
| `def('NAME')` command names | 432 | 441 |
| keys in `app/lang/en.json` | 13,814 | 14,167 (353 new, 3 changed) |

The nine new command names: HOLENOTE, THREADNOTE, CBORENOTE, CSINKNOTE, UPDATENOTES, VP3D, VP3DTAB, GLCARD,
RENDERSTATS. The sixteen new modules: `holenote.js`, `holenote-cmd.js`, `vp3d-cmd.js`, `viewport3d-draw.js`,
`viewport3d-flat.js`, `viewport3d-screen.js`, `sheetviews.js`, `sheetviews-cad.js`, `sheetviews-io.js`,
`sheetviews-panel.js`, `sheetset-ps.js`, `hatch-bar.js`, `hatch-restyle.js`, `clearance.js`, `pdfimport-plus.js`,
`rightmenu-cad.js`. The three changed texts are `@context` and two `frame.ui.*` keys of the frame analysis, which
this port does not have.

The shared shell (`devshell/site/`): 16 files differ outside the language files; its English catalog goes from 3,009
to 3,011 keys. The one change a person sees in every app is a **Report a problem** button in the title bar, before Help
and Settings (`app-workspace.js`), which opens About's report form.

Studio's hub (`getcadcraft/studio`, `studio-v0.14.0` → `studio-v0.14.2`): 86 files differ, 76 of them language files.
The code change is Settings › Opening files as a searchable list of every file type (`hub/route.js` with a generated
table, `routes.gen.js`, 177 types) and a list of formats asked from the site every three days (`formats-feed.js`); 4
new keys.

The other seven apps, `app/` outside `lang/` and `addons/` (files changed, lines added / removed): ModelCraft 586,
+3,988 / −652; BimCraft 1,441, +32,598 / −2,033; MarkupCraft 27, +275 / −50; TakeoffCraft 72, +16,960 / −69;
CivilCraft 722, +4,465 / −1,027; DetailCraft 50, +789 / −80; PartCraft 1,267, +11,528 / −1,664.

## The words

`assets/lang/cadcraft/0.14.2/en.json` holds the 353 keys 0.14.2's English catalog adds to 0.14.0's, texts unchanged,
laid over the 0.5, 0.12.1 and 0.14.0 files at run time (`cc_ui_egui::lang::CADCRAFT_0142`, the SerenityOS host's
`serenity_lang`). None of the 353 is in an earlier file. Studio's 4 new keys are not taken: the list they belong to is
not ported.

## Slice plan

CadCraft first: `cadcraft-serenity` is CadCraft only, and `cadcraft-egui` shows the same engine under the PRO-cad1
layout. Each slice is the model ported function for function, the command with the reference's prompts, ported tests,
then its row here and in `docs/gaps.md`.

| # | Slice | 0.14.2 source | State |
|---|---|---|---|
| U1 | **Words**: the 353 new keys, wired into both programs | `app/lang/en.json` | landed (FP142.1) |
| U2 | **The CadCraft-only window speaks the later releases' words**: its command line read only the 0.5 catalog, so a command brought forward from 0.12.1, 0.14.0 or 0.14.2 printed its key names there | found while wiring U1 | landed (FP142.2) |
| U3 | **Hole notes**: a hole note, a thread note, a counterbore and a countersink note placed with one pick; the notes follow their circles; UPDATENOTES rewrites them | `holenote.js`, `holenote-cmd.js`, `chamfernote.js` (the note settings' three new groups) | landed (FP142.10–14, and FP142.15 after an independent read): HOLENOTE, THREADNOTE, CBORENOTE, CSINKNOTE, UPDATENOTES |
| U4 | **UNITS** says that angles stay in degrees when lengths are in feet and inches | `commands.js` | landed (FP142.20) |
| U5 | **Report a problem** in the PRO-cad1 title bar, before Help and Settings; it opens About's report form | `devshell/site/assets/js/app-workspace.js` | landed (FP142.30) |
| U6 | **Interface rows** for the four note commands in the list of commands, and their tool drawings. The reference puts them on no ribbon tab, menu or toolbar either: they are typed | `input-cadcraft.js` | landed (FP142.40) |
| U7 | **The version a person sees is 0.14.2** | | landed (FP142.90) |

Found while the slices were run in a guest, and fixed in the same step: in the CadCraft-only window an answer typed
while a command was asking lost its first character when that was a view key (a radius of 10 arrived as 0), and a
one-word answer was replaced by a suggested command name (FP142.16). Both were so in the 0.14.0 package.

Run in a SerenityOS guest on 2026-12-13 (test packages built from this tree, typed through the keyboard): in the
all-apps window HOLENOTE, THREADNOTE, CBORENOTE, CSINKNOTE, UPDATENOTES, UNITS and the Report a problem button; in
the CadCraft-only window HOLENOTE, THREADNOTE and UNITS. What was seen wrong is in `docs/gaps.md`.

## Left for later

From the release notes of 0.14.2, what is not in this forward-port and why:

- **3D solids in a sheet viewport** (VP3D, VP3DTAB; `vp3d-cmd.js`, `viewport3d*.js`): stands on the sheet's 3D
  viewport drawing of 0.14.0 (`viewport3d.js`), which this port never got.
- **A copy pastes onto the floor you are on** (`clipboard.js`, `floors.js`): this port has no floors in CadCraft.
- **Review changes and Check standards** (`review-ui.js`, `standards-ui.js`): neither panel is in this port.
- **Account sync** (`app-account-sync.js`): needs an account and the site; this build has neither.
- **Add-ons in every interface language**: no add-on is ported (`addons/README.md`).

Also changed in 0.14.2 and not ported:

- the hatch bar and HATCH's preview while objects are being selected (`hatch-bar.js`, `hatch-restyle.js`,
  `hatch-panel.js`, `commands.js`); the right-click shortcut menu and its setting (`rightmenu-cad.js`); the options
  list by the crosshair on ↓;
- sheet views and callouts (`sheetviews*.js`), page setups of a sheet set (`sheetset-ps.js`), the plot and page setup
  dialogs, DWF, the PDF underlay and PDF import options (`plot-ui.js`, `pagesetup-ui.js`, `dwf.js`, `pdfunder.js`,
  `pdfimport-plus.js`);
- CENTERMARK's settings on the Mechanical page and the Mechanical page itself (`dims-ors-cmd.js`, `dimstyle-ui.js`):
  this port has no CENTERMARK and no dimension style dialog; the note settings are kept and read, and can be set only
  by a file that carries them;
- GLCARD and RENDERSTATS: they report on the browser's graphics card path, which these programs do not have;
- `clearance.js`, the DWG reader's changes (`app/dwg/`), `walk.js`, `fields.js`, `params.js` and the rest of the 63
  changed modules;
- Studio's Settings › Opening files list and the formats feed: the start screen has no Settings › Opening files, and
  the feed needs the site;
- the other seven apps' own changes (the numbers above): none is in this plan.

## Rules for every slice

As in `docs/forward-port-0.14.0.md`: reference module read as source, behaviour pinned by ported tests before the Rust
lands, a command has `params` documentation, an `enabled` reason and a test, the SerenityOS programs keep building. One
commit per task id, `FP142.<n>`, no trailers.
