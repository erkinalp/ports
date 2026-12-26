# Assets

Every file under `assets/` has a row here (author, source, licence). `cargo xtask assets` fails otherwise.
Prefer art generated in code.

| File | Author | Source | Licence |
|---|---|---|---|
| assets/samples/base-plan.dwg | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/base-plan.dwg`, also in the public app repos) | Apache-2.0 |
| assets/fonts/Inter-Regular.ttf | The Inter Project Authors (rsms) | https://github.com/rsms/inter v4.1 release | OFL-1.1 (assets/fonts/Inter-OFL.txt) |
| assets/fonts/Inter-OFL.txt | The Inter Project Authors | Inter v4.1 release | OFL-1.1 text |
| assets/fonts/Archivo-Variable.ttf | The Archivo Project Authors (Omnibus-Type) | https://github.com/Omnibus-Type/Archivo `fonts/variable/Archivo[wdth,wght].ttf` at 211127690e8f (sha256 664bbeb1…ec556d); CadCraft 0.7's UI face | OFL-1.1 (assets/fonts/Archivo-OFL.txt) |
| assets/fonts/Archivo-OFL.txt | The Archivo Project Authors | Archivo repository OFL.txt at 211127690e8f | OFL-1.1 text |
| assets/fonts/JetBrainsMono-Regular.ttf | JetBrains | https://github.com/JetBrains/JetBrainsMono v2.304 release | OFL-1.1 (assets/fonts/JetBrainsMono-OFL.txt) |
| assets/fonts/JetBrainsMono-OFL.txt | JetBrains | JetBrains Mono v2.304 release | OFL-1.1 text |
| assets/samples/kitchen-equipment.dwg | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/kitchen-equipment.dwg`, also in the public app repos; links base-plan.dwg) | Apache-2.0 |
| assets/samples/bimcraft-house.ifc | CadCraft | CadCraft's own public showcase model (getcadcraft.com `fixtures/showcase/bimcraft-house.ifc`), the 3D IFC sample | Apache-2.0 |
| assets/samples/civilcraft-sample-site.csv | CadCraft | CivilCraft 0.5's own sample site (`public_html/assets/apps/civilcraft/dev/sample-site.csv`, frozen at 594ab3e: 276 synthetic survey points at state-plane coordinates), unchanged | Apache-2.0 |
| assets/samples/partcraft-bracket.pcscript | CadCraft | The PartCraft sample part, written for the test version in PartCraft's own script form (.pcscript 1): a bracket with parameters, a fillet, chamfers, a bolt-hole pattern and a slot | Apache-2.0 |
| studio/cadcraft-web/favicon.svg | CadCraft | drawn for this repo (a pick box on the brand blue) | Apache-2.0 |
| assets/lang/bimcraft/en.json | CadCraft | BimCraft 0.5's own language catalog (`public_html/assets/apps/bimcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/bimcraft/es-MX.json | CadCraft | BimCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/bimcraft/0.14.0/en.json | CadCraft | the photometry reader's messages (`ies.*`, `ldt.*`, `photo.empty`: the error keys `app/mep/photometry.js` returns, which no catalog of the JavaScript apps has), written for the port, laid over the frozen 0.5 file at run time | Apache-2.0 |
| assets/lang/cadcraft/en.json | CadCraft | CadCraft 0.5's own language catalog (`public_html/assets/apps/cadcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/cadcraft/es-MX.json | CadCraft | CadCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/cadcraft/0.12.1/en.json | CadCraft | the `layerstate.*` strings of CadCraft 0.12.1's English catalog (`app/lang/en.json` at `cadcraft-v0.12.1`), laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/lang/cadcraft/0.14.0/en.json | CadCraft | strings of CadCraft 0.14.0's English catalog (`app/lang/en.json` of `getcadcraft/cadcraft` at `cadcraft-v0.14.0`, 0265b5b), keys and texts unchanged, sorted by key: the 2,384 it adds to 0.12.1's, and 6 older keys the commands brought forward need (`cmd.polygon.regular_polygon`, `cmd.vplayer.help`, four `editdepth.copy.*`); laid over the 0.5 and 0.12.1 files at run time | Apache-2.0 |
| assets/lang/cadcraft/0.15.0/en.json | CadCraft | the 704 strings CadCraft 0.15.0's English catalog adds to 0.14.2's (`app/lang/en.json` of `getcadcraft/cadcraft` at `cadcraft-v0.15.0`, 828900a), keys and texts unchanged; laid over the 0.5, 0.12.1, 0.14.0 and 0.14.2 files at run time | Apache-2.0 |
| assets/lang/cadcraft/0.16.0/en.json | CadCraft | the 665 strings CadCraft 0.16.0's English catalog adds to 0.15.0's, and the 9 whose text changed (`app/lang/en.json` of `getcadcraft/cadcraft` at `cadcraft-v0.16.0`, 82d2d9e), keys and texts unchanged; laid over the 0.5, 0.12.1, 0.14.0, 0.14.2 and 0.15.0 files at run time | Apache-2.0 |
| assets/lang/cadcraft/0.14.2/en.json | CadCraft | the 353 strings CadCraft 0.14.2's English catalog adds to 0.14.0's (`app/lang/en.json` of `getcadcraft/cadcraft` at `cadcraft-v0.14.2`, 01717f7), keys and texts unchanged, sorted by key; laid over the 0.5, 0.12.1 and 0.14.0 files at run time | Apache-2.0 |
| assets/lang/cadcraft/ws/en.json | CadCraft | the `ws.*` strings (the interface styles' words: options bar, palettes, view bar) of the CadCraft app's English catalog (`app/lang/en.json` at 1f6e958), laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/workspaces/pro-cad1.ccworkspace.json | CadCraft | the web shell's PRO-cad1 Ribbon interface style (`public_html/assets/workspaces/pro-cad1.ccworkspace.json` at 58dd631), unchanged | Apache-2.0 |
| assets/lang/modelcraft/en.json | CadCraft | ModelCraft 0.5's own language catalog (`public_html/assets/apps/modelcraft/dev/lang/en.json`, frozen at 594ab3e), plus every key ModelCraft 0.14.0 adds to it (`app/lang/en.json` of `getcadcraft/modelcraft` at `modelcraft-v0.14.0`, keys and texts unchanged; 0.5 keys keep their 0.5 text; the `bc.*` / `mrep.*` keys Spanish is authored here), plus the 0.16.0 `sx.split.sheet` jigsaw/teeth keys (from `modelcraft-v0.16.0`, Spanish from its `es-MX.json`) | Apache-2.0 |
| assets/lang/modelcraft/es-MX.json | CadCraft | ModelCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), plus the keys ModelCraft 0.14.0's es-MX catalog adds (`app/lang/es-MX.json` at `modelcraft-v0.14.0`), unchanged; keys the Spanish catalog lacks fall back to English as there | Apache-2.0 |
| assets/lang/detailcraft/0.12.1/en.json | CadCraft | the keys DetailCraft 0.12.1's English catalog (`app/lang/en.json` of `getcadcraft/detailcraft` at `detailcraft-v0.12.1`) adds to 0.5's, keys and texts unchanged, sorted by key: laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/lang/detailcraft/0.12.1/es-MX.json | CadCraft | the keys DetailCraft 0.12.1's es-MX catalog adds to 0.5's, keys and texts unchanged, sorted by key: laid over the frozen 0.5 catalog at run time | Apache-2.0 |
| assets/lang/detailcraft/0.14.0/en.json | CadCraft | every key DetailCraft 0.14.0's English catalog (`app/lang/en.json` at `detailcraft-v0.14.0`, 80ae8b7) adds to or changes from 0.5's (3,019 keys: 3,008 added + 11 changed), keys and texts unchanged, sorted by key: laid over the 0.5 and 0.12.1 catalogs at run time | Apache-2.0 |
| assets/lang/detailcraft/0.14.0/es-MX.json | CadCraft | every key DetailCraft 0.14.0's es-MX catalog adds to 0.5's (2,741 keys), keys and texts unchanged, sorted by key: laid over the 0.5 and 0.12.1 catalogs at run time | Apache-2.0 |
| assets/lang/detailcraft/0.16.0/en.json | CadCraft | every key DetailCraft 0.16.0's English catalog (`app/lang/en.json` of `getcadcraft/detailcraft` at `detailcraft-v0.16.0`, 08e86c7) adds to or changes from 0.5/0.12.1/0.14.0 (503 keys: 497 added + 6 changed), keys and texts unchanged, sorted by key: laid over the 0.5, 0.12.1 and 0.14.0 catalogs at run time | Apache-2.0 |
| assets/lang/detailcraft/0.16.0/es-MX.json | CadCraft | every key DetailCraft 0.16.0's es-MX catalog adds to or changes from 0.5/0.12.1/0.14.0 (782 keys: 763 added + 19 changed), keys and texts unchanged, sorted by key: laid over the 0.5, 0.12.1 and 0.14.0 catalogs at run time | Apache-2.0 |
| assets/lang/modelcraft/en.json | CadCraft | ModelCraft 0.5's own language catalog (`public_html/assets/apps/modelcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/modelcraft/es-MX.json | CadCraft | ModelCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/takeoffcraft/en.json | CadCraft | TakeoffCraft 0.5's own language catalog (`public_html/assets/apps/takeoffcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/takeoffcraft/es-MX.json | CadCraft | TakeoffCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/takeoffcraft/0.14.0/en.json | CadCraft | the 1,532 keys TakeoffCraft 0.14.0's English catalog (`app/lang/en.json` of `getcadcraft/takeoffcraft` at `takeoffcraft-v0.14.0`) adds to the frozen 0.5 catalog, keys and texts unchanged, sorted by key; laid over the 0.5 file at run time | Apache-2.0 |
| assets/lang/takeoffcraft/0.14.0/es-MX.json | CadCraft | the 1,441 keys TakeoffCraft 0.14.0's `app/lang/es-MX.json` at the same tag adds to the 0.5 draft (ships as draft; untranslated new keys fall back to the English overlay), laid over the 0.5 file at run time | Apache-2.0 |

| apps/takeoffcraft/takeoff/src/carbon_starter.json | CadCraft | the 19 starter embodied-carbon factor rows of TakeoffCraft 0.14.0's `app/carbon-factors.js` (`STARTER`), copied as JSON unchanged (`checked: false`, `source: "starter"`) | Apache-2.0 || assets/lang/civilcraft/en.json | CadCraft | CivilCraft 0.5's own language catalog (`public_html/assets/apps/civilcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/civilcraft/es-MX.json | CadCraft | CivilCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/civilcraft/0.14.0/en.json | CadCraft | keys CivilCraft 0.14.0's English catalog (`app/lang/en.json` at `civilcraft-v0.14.0`) adds to the frozen 0.5 catalog, keys and texts unchanged, laid over the 0.5 catalog at run time | Apache-2.0 |
| assets/lang/civilcraft/0.14.0/es-MX.json | CadCraft | keys CivilCraft 0.14.0's Spanish (Mexico) catalog (`app/lang/es-MX.json` at `civilcraft-v0.14.0`) adds for the same keys, laid over the 0.5 catalog at run time | Apache-2.0 |
| assets/lang/markupcraft/en.json | CadCraft | MarkupCraft 0.5's own language catalog (`public_html/assets/apps/markupcraft/dev/lang/en.json`, frozen at 594ab3e), unchanged | Apache-2.0 |
| assets/lang/markupcraft/es-MX.json | CadCraft | MarkupCraft 0.5's own language catalog (`…/lang/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |
| assets/lang/markupcraft/0.14.0/en.json | CadCraft | the 1,247 keys MarkupCraft 0.14.0's English catalog (`app/lang/en.json` of `getcadcraft/markupcraft` at `markupcraft-v0.14.0`, 600b164) adds to the frozen 0.5 catalog, keys and texts unchanged, sorted by key; laid over the 0.5 file at run time | Apache-2.0 |
| assets/lang/markupcraft/0.14.0/es-MX.json | CadCraft | the 1,198 keys MarkupCraft 0.14.0's `app/lang/es-MX.json` at the same tag adds to the 0.5 draft (ships as draft; the 49 untranslated new keys fall back to the English overlay), laid over the 0.5 file at run time | Apache-2.0 |
| assets/lang/shell/en.json | CadCraft | the 0.5 app shell's language catalog (`public_html/assets/lang/shell/en.json`, frozen at 594ab3e: Settings, Help, Recent files), unchanged | Apache-2.0 |
| assets/lang/shell/es-MX.json | CadCraft | the 0.5 app shell's language catalog (`…/lang/shell/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |

Test data and fuzz seeds (outside `assets/`, listed for the record):

| File | Author | Source | Licence |
|---|---|---|---|
| studio/ui-egui/help/<app>/*.md, studio/ui-egui/help/common/*.md | CadCraft | the 0.5 Markdown help of the eight apps (`public_html/assets/apps/<app>/dev/help/*.md`) and the basics every app shares (`public_html/assets/help/common/*.md`), frozen at 594ab3e, unchanged; compiled into the help panel (help_files.rs) | Apache-2.0 |
| studio/ui-egui/help/detailcraft/{check-against-ids,concrete-and-seismic,concrete-column-reinforcement,connection-checks,connection-templates,constructability,design-checks,elevation-depth,erection-movie,follow-in-live,foundation-checks,frame-analysis,framing-panels,issues-and-revisions,mitres,my-objects,plant-steel,rebar-congestion,reference-pictures,reinforced-concrete,shaped-plates,split-view,steel-stair,supplier-stock,tapered-beam,usd,weld-checks,whats-new-0-7,whats-new-0-9,whats-new-0-10,whats-new-0-11,whats-new-0-12,wind-seismic-combinations}.md | CadCraft | the English help topics DetailCraft 0.12.1 and 0.14.0 add to 0.5's (`app/help/*.md` of `getcadcraft/detailcraft` at `detailcraft-v0.14.0`, unchanged); compiled into the help panel (help_files.rs) | Apache-2.0 |
| apps/cadcraft/io-cad/tests/data/base-plan.dxf | CadCraft | CadCraft's own public test fixture (getcadcraft.com `fixtures/dwg/base-plan.dxf`); also the `cad_dxf_read` fuzz seed `fuzz/seeds/cad_dxf_read/base-plan.dxf` | Apache-2.0 |
| apps/cadcraft/io-cad/tests/data/save-fixture.json | CadCraft | generated from the synthetic drawing in CadCraft's `tools/cadcraft-test/dwg-save-check.mjs` (no client data) | Apache-2.0 |
| fuzz/seeds/cad_dxf_read/save-fixture-2000.dxf | CadCraft | that fixture saved as DXF 2000 by cc-io-cad | Apache-2.0 |
| fuzz/seeds/dwg_roundtrip/sink-AC10{15,21,32}.dwg | CadCraft | written by cc-io-dwg's writer from public fixture content | Apache-2.0 |
| fuzz/seeds/cad_raster/{png4x4,png3x2}.png, jpeg-header.jpg | CadCraft | 4 × 4 and 3 × 2 RGBA PNGs and a 23-byte JPEG frame header, generated in code for the picture decoder | Apache-2.0 |
| assets/data/civilcraft/crs-db.json | CadCraft | CivilCraft 0.5's coordinate system catalog (`civilcraft/dev/crs-db.json`, frozen at 594ab3e), unchanged; generated by CadCraft's make-crs-db.py from the EPSG registry through PROJ 9.5.1 — EPSG Geodetic Parameter Dataset terms of use (free to use and redistribute, attribution to the IOGP EPSG dataset) | Apache-2.0 (our file) / EPSG terms (its data) |
| assets/data/civilcraft/crs-wkt.json | CadCraft | CivilCraft 0.5's ESRI WKT per EPSG code for .prj files (`civilcraft/dev/crs-wkt.json`, frozen at 594ab3e), unchanged; generated from the EPSG registry through PROJ 9.5.1 — EPSG Geodetic Parameter Dataset terms of use | Apache-2.0 (our file) / EPSG terms (its data) |
| assets/lang/studio/en.json | CadCraft | CadCraft Studio 0.5's hub language catalog (`studio` repo `hub/lang/en.json` at 57640c4), unchanged | Apache-2.0 |
| assets/lang/studio/es-MX.json | CadCraft | CadCraft Studio 0.5's hub language catalog (`hub/lang/es-MX.json` at 57640c4; ships as draft), unchanged | Apache-2.0 |
| assets/lang/studio/0.14.0/en.json | CadCraft | the 382 strings CadCraft Studio 0.14.0's hub catalog adds to 0.5's (`hub/lang/en.json` of `getcadcraft/studio` at `studio-v0.14.0`, 38a6a74), keys and texts unchanged, sorted by key; laid over the 0.5 file at run time | Apache-2.0 |
| assets/lang/catalog/en.json | CadCraft | The site catalog's app words (`public_html/assets/lang/catalog/en.json`, frozen at 594ab3e: role, tagline, short), unchanged | Apache-2.0 |
| assets/lang/catalog/es-MX.json | CadCraft | The site catalog's app words (`…/catalog/es-MX.json`, frozen at 594ab3e; draft), unchanged | Apache-2.0 |
| assets/lang/shell/en.json | CadCraft | The 0.5 shell's language catalog (`public_html/assets/lang/shell/en.json`, frozen at 594ab3e: the recovery dialog's words), unchanged | Apache-2.0 |
| assets/lang/shell/es-MX.json | CadCraft | The 0.5 shell's language catalog (`…/shell/es-MX.json`, frozen at 594ab3e; ships as draft), unchanged | Apache-2.0 |

Test fixtures outside `assets/` that came from CadCraft's own repositories:

| File | Author | Source | Licence |
|---|---|---|---|
| studio/live/tests/vectors.json | CadCraft | Studio Live's shared test vectors, getcadcraft.com `tools/live-test/vectors.json` (protocol 1, frozen at 594ab3e; 40 KB), unchanged; `the_copy_is_the_sites` checks it against the site's file when present | Apache-2.0 |
