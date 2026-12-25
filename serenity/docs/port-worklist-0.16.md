# Port worklist: CadCraft core, JavaScript 0.16.0 against the Rust

What the Rust port is missing from the CadCraft core, module by module. Source of truth for the JavaScript: tag `cadcraft-v0.16.0` of the public CadCraft repository, folder `app/`. The full table (all 666 modules) is in `port-worklist-0.16.csv`.

## Method and limits

- Every module-level function of each JavaScript release was extracted with its size in lines, and looked up by name (camelCase to snake_case) among the functions of the Rust tree. The control module `lencalc.js` (ported with JS oracle tests) matches 88%.
- "Matched" means a Rust function with that name exists. It does not prove the behaviour is the same. "No match" means no such function, not necessarily no feature: the 19 modules listed below were checked by reading the JavaScript and searching the Rust for the behaviour.
- Modules that use the browser (DOM, canvas, WebGL) are marked `ui`; the Rust rewrites those in egui, so their names rarely match.
- Only functions at the top level of a module are counted. Logic inside classes and large command tables is not.

## Result

Across the pure-logic modules, function-line match with the Rust is 54% at 0.10.0 and 45% at 0.16.0. The JavaScript logic grew by about 20,500 lines from 0.10.0 to 0.16.0; matched Rust logic grew by about 6,000.

## Update 2026-12-25

The nine modules marked MISSING below were ported as libraries on 2026-12-25 (FP17.101–123); see `docs/gaps.md` for what each still lacks. The table is the state before that pass.

## Hand-checked modules (the largest unmatched ones)

| Module | Verdict | Evidence |
|---|---|---|
| `classes.js` (262 of 326 lines unmatched, from 0.10.0) | **MISSING** | no object classes (the second way to organise a drawing) |
| `diagram.js` (444 of 545 lines unmatched, from 0.10.0) | **MISSING** | no Mermaid, D2, PlantUML, CSV or draw.io text-to-diagram code |
| `hatch-gradient.js` (299 of 434 lines unmatched, from 0.10.0) | **MISSING** | no gradient fills in the CadCraft hatch code (`cad-geom/src/hatch.rs` has none) |
| `hosted-client.js` (442 of 451 lines unmatched, from 0.16.0) | **MISSING** | no hosted-connector client (`studio/live` is the classroom relay, a different feature) |
| `metafile.js` (567 of 590 lines unmatched, from 0.12.1) | **MISSING** | no EMF/WMF reader or painter anywhere in the Rust tree |
| `ole.js` (399 of 466 lines unmatched, from 0.10.0) | **MISSING** | no compound-file (MS-CFB) reader, no OLE preview, no OLE writer |
| `pdf-vector.js` (291 of 343 lines unmatched, from 0.10.0) | **MISSING** | no PDFATTACH/PDFIMPORT vector extraction for CadCraft (`io-cad/src/pdfimage.rs` is raster) |
| `standards.js` (286 of 508 lines unmatched, from 0.14.0) | **MISSING** | no `.ccstandards` file or drawing standards check |
| `tables-cad.js` (295 of 351 lines unmatched, from 0.10.0) | **MISSING** | no CAD table objects (CADCRAFT_TABLE) in CadCraft |
| `arrays.js` (473 of 542 lines unmatched, from 0.10.0) | **PARTIAL** | plain rectangular and polar arrays exist (`engine/src/cmd/arrange.rs`, `array_cmd`, `array_copies`). The editable (associative) array, its CADCRAFT_ARRAY data, grips, explode and replace-item are absent |
| `dyn-eval.js` (320 of 419 lines unmatched, from 0.12.1) | **PARTIAL** | `io-cad/src/dyn_blocks.rs` (815 lines) reads and writes DWG dynamic blocks with their visibility states. Nothing evaluates parameters and actions (stretch, flip, lookup, array) |
| `agents.js` (646 of 794 lines unmatched, from 0.10.0) | **re-architected, not checked in depth** | MCP/agent wiring lives in `studio/mcp`; `installAgents` (546 lines) has no same-named function |
| `blockforms.js` (397 of 433 lines unmatched, from 0.14.0) | **not applicable** | batching/painting of block references for Canvas Path2D; the Rust app has its own renderer |
| `commands3d.js` (397 of 427 lines unmatched, from 0.10.0) | **present, renamed** | `engine/src/cmd/solid3d.rs` (1,134 lines), `bool3d.rs`, UI `cad3dtab.rs`: EXTRUDE, PRESSPULL, BOX, CYLINDER, WEDGE, 3DORBIT, VSCURRENT |
| `geom.js` (580 of 2181 lines unmatched, from 0.10.0) | **mostly present** | 73% of function lines match by name; the unmatched 48 functions are small helpers (distBlock, lineLeft, blockBox, richRuns, ...). Not checked one by one |
| `host.js` (619 of 841 lines unmatched, from 0.10.0) | **not applicable** | the browser host shell (recent files, sessions, folder handles); the Rust app is native |
| `layertools.js` (402 of 497 lines unmatched, from 0.10.0) | **present, renamed** | `engine/src/cmd/layers.rs`, `cad/src/layertools.rs`, `laytrans.rs`, `laywalk.rs`: LAYISO, LAYMRG, LAYWALK |
| `pcommands.js` (467 of 499 lines unmatched, from 0.10.0) | **present, renamed** | `engine/src/cmd/param.rs` (1,216 lines): GEOMCONSTRAINT / DIMCONSTRAINT commands |
| `walk.js` (308 of 452 lines unmatched, from 0.10.0) | **present, renamed** | `cad-geom/src/walk.rs` (859 lines) |

Of the 19, 9 are missing outright, 2 are partial, 4 were false alarms because the Rust uses other names, and 4 are mostly present, re-architected or not applicable.

## Next largest logic modules, not yet hand-checked

| Module | From | Lines | Unmatched lines | Rust files that matched |
|---|---|---|---|---|
| `anno-scale-cad.js` | 0.10.0 | 274 | 254 | small plot bimres |
| `tables.js` | 0.10.0 | 402 | 245 | mleaderstyle asm_pack nest_stock |
| `acis-cad.js` | 0.10.0 | 302 | 243 | ocr cadset util |
| `draft-small.js` | 0.10.0 | 241 | 241 | - |
| `textrecover.js` | 0.15.0 | 493 | 213 | gsolve thin_region shading_images |
| `pdfimport-curves.js` | 0.16.0 | 236 | 201 | vec arcs arcs_lib |
| `packver.js` | 0.10.0 | 201 | 190 | usd_codec exr_cube dxf_model |
| `floors.js` | 0.10.0 | 216 | 188 | reference model slabs |
| `bomzones-cad.js` | 0.10.0 | 254 | 187 | xdata w_objects compare |
| `drawing-content.js` | 0.14.0 | 237 | 182 | laytrans js readers |
| `dyn-values.js` | 0.12.1 | 237 | 180 | geomclean gis_analysis nurbs |
| `walls-tools.js` | 0.10.0 | 211 | 180 | script table_read commands |
| `region2d.js` | 0.10.0 | 233 | 175 | script gsolve my_objects |
| `walls-joins.js` | 0.10.0 | 183 | 175 | wapi mep_route_systems wind_seismic_asce7 |
| `blockparams.js` | 0.10.0 | 818 | 173 | blockparams bits asm_links |
| `dimkinds.js` | 0.10.0 | 204 | 173 | dimbreak vec geom |
| `mline-edit.js` | 0.15.0 | 345 | 166 | dwg3d mep_layout nurbs_vec |
| `tables-cmd.js` | 0.10.0 | 179 | 166 | mleaderstyle report props |
| `autocomplete.js` | 0.10.0 | 286 | 163 | gis_poly plate_mesh emboss |
| `crs-pick-shared.js` | 0.10.0 | 249 | 162 | jv crs civilmass |
| `cadui-cmdline.js` | 0.11.0 | 159 | 159 | - |
| `stdlib.js` | 0.10.0 | 182 | 159 | crs_pick inputprof plantsteel |
| `stb.js` | 0.12.1 | 339 | 157 | plotstyle plot dwg_import |
| `cadui-textedit.js` | 0.11.0 | 151 | 151 | - |
| `mtext.js` | 0.10.0 | 206 | 151 | formula expr doc_query |
| `paramblock-item.js` | 0.12.1 | 395 | 150 | blockparams nest_stock laser |
| `pdfimport-fills.js` | 0.16.0 | 200 | 148 | plot clipjob mep_ufh_geom |
| `swsketch.js` | 0.10.0 | 197 | 145 | swsketch sketch jv |
| `groups.js` | 0.10.0 | 198 | 143 | asm_groups model holenote |
| `geodwg.js` | 0.10.0 | 390 | 141 | featureline mesh_curve jsx |
| `acis-plan.js` | 0.12.1 | 138 | 138 | - |
| `plotstyle.js` | 0.10.0 | 290 | 136 | plotstyle model_links bidsend |
| `thumbnail.js` | 0.12.1 | 135 | 133 | appicon pt_output dir |
| `toolpalettes.js` | 0.14.0 | 198 | 130 | model arch_symbol_sets skp |
| `legacy-text.js` | 0.10.0 | 181 | 128 | folder vff ifc_journal |
| `clipboard.js` | 0.10.0 | 342 | 127 | clip tables_formula step |
| `connectors.js` | 0.14.0 | 193 | 126 | refgeom mesh_curve sketch |
| `spline-cmd.js` | 0.10.0 | 141 | 126 | mep_write intersection mep_layout |
| `shx.js` | 0.10.0 | 268 | 125 | exr_write mod edit |
| `plan2d-open.js` | 0.12.1 | 124 | 123 | usd_codec |
