# Forward-porting to CadCraft 0.15.0

Status: **the slices below landed 2026-12-16**; what each leaves open is in `docs/gaps.md`, "Against 0.15.0". 0.15.0
is a minor release and this is not all of it: the slices are commands a person types and fixes they can see.
Everything else is listed under "Left for later". The rules are those of the earlier forward-ports
(`docs/forward-port-0.12.1.md`, "Rules for every slice").

## What 0.15.0 is, and where it lives

- Release `cadcraft-v0.15.0` in **getcadcraft/cadcraft** (tag at `828900a`, published 2026-12-16); Studio is
  `studio-v0.15.0` (`90daac3`). This port stood at 0.14.2.
- The reference is the JavaScript application at the tag, read as source; expected values in the tests come from its
  own tests and from running its modules under `node`.

## The measured delta (0.14.2 to 0.15.0, CadCraft `app/`)

38 new top-level modules and 106 changed ones; 704 new strings and 10 changed; new command names BESTFIT, BLENDMODE,
CHANGE, CHPROP, CLIPMASK, COPYTOLAYER, GUIDES, LAYDUP, LAYMCH, MLEDIT, MOCORO, RULERS, SCRIPT, SHOWPLOTSTYLES,
TXTRECOVER, TXTTEACH.

## Slices

| Task | What | 0.15.0 source |
|---|---|---|
| FP15.1 | the 704 new strings (`assets/lang/cadcraft/0.15.0/en.json`) | `app/lang/en.json` |
| FP15.10 | LAYMCH, COPYTOLAYER | `layermove.js`, `layermove-cmds.js` |
| FP15.11 | LAYDUP | `layermove-cmds.js`, `layernames.js` |
| FP15.12 | CHPROP, CHANGE | `propcmds.js` |
| FP15.13 | MOCORO | `mocoro-cmd.js` |
| FP15.20 | US survey feet as a drawing unit (engine, DXF, DWG) | `units.js`, `dxf*.js`, `dwg-*.js`, `clipboard.js` |
| FP15.21 | SCRIPT | `script-cmd.js`, `agents.js` |
| FP15.22 | BESTFIT | `align.js` |
| FP15.23 | US survey feet offered by Studio | |
| FP15.30 | QR codes keep the timing squares | `qr-encode.js` |
| FP15.31 | "2 lines" in selection counts | `props.js` |
| FP15.32 | a plain list of aliases is read | `aliases.js` |
| FP15.40 | SCRIPT's file picker in both windows; a dropped .scr in Studio | `appload.js`, `cadcraft.js` |
| FP15.41 | the undo list at 500 steps | `doc.js` |
| FP15.42 | long scripts read in one pass | `appload.js` |
| FP15.43 | UNDO inside a script stops at its start | |
| FP15.90 | the version a person sees is 0.15.0 | |

## Left for later

- TXTRECOVER and TXTTEACH (text from lines); MLEDIT (this port has no editable multiline object).
- Rulers and guides; blend modes and clipping masks; SHOWPLOTSTYLES (the drawing view applies no plot style table).
- SVG and `.ai` export; location in PDF plots and PDF attach by location; WKT coordinate systems; pictures saved with
  other programs' objects; solids inside blocks in the 3D tab; several linked drawings at once.
- The object menu's new panels, toolbar customising, highlight and grip colors, layer-colored handles, the Rail and
  Focus layouts, the Documents panel, the Python notebook, background job pill, White Label, add-on interfaces.
- A typed `x,y` is still read from the origin here; the reference reads it from the last point by default.
- The other seven apps' own changes.
