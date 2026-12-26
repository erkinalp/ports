# 0.16.0 gap slice queue (estimated, ~400 JS logic lines per slice)

Generated 2026-12-24 from the per-app hand-check worklists (`worklists/<app>.md`). One row = one slice unit.

**Excluded (proprietary, ported by Richard only):** `rvt-reader` (bimcraft 320 ln / 1 slice, takeoffcraft 360 ln / 1 slice) and the adjacent `rvt-convert` (37 ln). `https://getcadcraft.com/library/addons/revit-reader` states License: Proprietary (CadCraft's own license, not open source).


## cadcraft (39 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| CAD-001 | addons | 1/5 | 375 | ABSENT | Add-on loader: manifest check, package store, link packages, add-on API/DOM host (ownDataHost 1475, checkManifest, linkPackage, liveHost, jo |
| CAD-002 | addons | 2/5 | 375 | ABSENT | Add-on loader: manifest check, package store, link packages, add-on API/DOM host (ownDataHost 1475, checkManifest, linkPackage, liveHost, jo |
| CAD-003 | addons | 3/5 | 375 | ABSENT | Add-on loader: manifest check, package store, link packages, add-on API/DOM host (ownDataHost 1475, checkManifest, linkPackage, liveHost, jo |
| CAD-004 | addons | 4/5 | 375 | ABSENT | Add-on loader: manifest check, package store, link packages, add-on API/DOM host (ownDataHost 1475, checkManifest, linkPackage, liveHost, jo |
| CAD-005 | addons | 5/5 | 375 | ABSENT | Add-on loader: manifest check, package store, link packages, add-on API/DOM host (ownDataHost 1475, checkManifest, linkPackage, liveHost, jo |
| CAD-006 | diagram | 1/2 | 358 | ABSENT | Text-to-diagram: mermaid/d2/plantuml/csv parse, layered graph layout, diagram entities (one 684-line mShape). |
| CAD-007 | diagram | 2/2 | 358 | ABSENT | Text-to-diagram: mermaid/d2/plantuml/csv parse, layered graph layout, diagram entities (one 684-line mShape). |
| CAD-008 | metafile | 1/2 | 322 | ABSENT | WMF/EMF metafile reader + drawer (readEmf 221, newDrawer 136, readWmf 120, paintMetafile 76) and bitmap extraction. |
| CAD-009 | metafile | 2/2 | 322 | ABSENT | WMF/EMF metafile reader + drawer (readEmf 221, newDrawer 136, readWmf 120, paintMetafile 76) and bitmap extraction. |
| CAD-010 | ole | 1/2 | 231 | ABSENT | OLE2: readCfb(99)/writeCfb(69), preview/metafile/bitmap extraction, OLE2FRAME creation for DXF/DWG. |
| CAD-011 | ole | 2/2 | 231 | ABSENT | OLE2: readCfb(99)/writeCfb(69), preview/metafile/bitmap extraction, OLE2FRAME creation for DXF/DWG. |
| CAD-012 | libitem | 1/2 | 225 | PARTIAL | Kind validators checkComponent(67)/checkPlant(47)/checkDynamic(42)/checkDataBlock(41)/checkKit(34)/checkTypeBlock(30)/checkBarrier(16), prev |
| CAD-013 | libitem | 2/2 | 225 | PARTIAL | Kind validators checkComponent(67)/checkPlant(47)/checkDynamic(42)/checkDataBlock(41)/checkKit(34)/checkTypeBlock(30)/checkBarrier(16), prev |
| CAD-014 | arrays | 1/2 | 220 | PARTIAL | Associative arrays: source/array blocks + CADCRAFT_ARRAY record, ARRAYEDIT, grips, item replacement, path/polar linking (most of arrays.js). |
| CAD-015 | arrays | 2/2 | 220 | PARTIAL | Associative arrays: source/array blocks + CADCRAFT_ARRAY record, ARRAYEDIT, grips, item replacement, path/polar linking (most of arrays.js). |
| CAD-016 | pdf-vector | 1/2 | 206 | ABSENT | PDF page vector extraction: extractPage(123), patterns, clips, images, text, cell marks. |
| CAD-017 | pdf-vector | 2/2 | 206 | ABSENT | PDF page vector extraction: extractPage(123), patterns, clips, images, text, cell marks. |
| CAD-018 | walls-cmd | 1/1 | 360 | ABSENT | 2D smart walls/doors/windows: geometry from lib/plan2d, commands, properties, grips, wall hooks. |
| CAD-019 | plot | 1/1 | 350 | PARTIAL | SVG export (toSvg/svgPath/svgImageData 134), embedded/CJK/Thai/RTL fonts (~95), PNG/picture blob + preview (~40), display-list extras (owner |
| CAD-020 | drawing-content | 1/1 | 342 | ABSENT | Drawing CONTENT: list blocks/layers/linetypes/styles from another drawing and bring them in (bringIn 185). |
| CAD-021 | tables | 1/1 | 330 | ABSENT | Tables data engine: table records, editing rows/cols/cells, formulas, file CSV/JSON import-export, layout (330). |
| CAD-022 | dyn-eval | 1/1 | 320 | ABSENT | Dynamic block parameter/action model + evaluation (dyn-eval.js: readDynModel, readAction, evalDyn, modelSpec). |
| CAD-023 | geom | 1/1 | 300 | PARTIAL | Rich MTEXT layout (~140), block pick/box/distance helpers (~170, partly covered in spirit), centre cues (~54), perp/tangent helpers (~50), l |
| CAD-024 | pdfunder | 1/1 | 298 | ABSENT | PDF underlay commands: attach page, import page vectors, clip, adjust, layers (importPage 127). |
| CAD-025 | tables-cad | 1/1 | 285 | ABSENT | CadCraft side of tables: record↔block mapping, DXF/DWG table fields, hooks, cell-at-point (285). |
| CAD-026 | pdfimport-plus | 1/1 | 280 | PARTIAL | PDFIMPORT extras: dash→linetype, join dashes, hatch from lines/patterns, lineweight mapping (~280). |
| CAD-027 | commands | 1/1 | 280 | PARTIAL | Command helpers for missing features: refedit (openRefEdit/closeRefEdit/typedAttEdit 50), -DIMSTYLE/-STYLE line editors (59), trim/arc/paste |
| CAD-028 | draft-small | 1/1 | 271 | ABSENT | Small drafting engines: walker/divide/measure, blend curves, CHSPACE, BOUNDARY poly smoothing, block replace (~271). |
| CAD-029 | geodwg | 1/1 | 266 | ABSENT | Drawing geodata/CRS stored in DWG/DXF (CADCRAFT_GEO), EPSG/WKT parsing, geo payload (266). |
| CAD-030 | classes | 1/1 | 256 | ABSENT | Vectorworks-style classes: class table, ByClass attributes, visibility, reclass/rename/delete (~256). |
| CAD-031 | hatch-gradient | 1/1 | 240 | PARTIAL | CadCraft gradient fills: gradientFill/gradientBands renders, G command/askGradient, spec↔gradient, DXF group read, xdata record (~240). |
| CAD-032 | fields-cad | 1/1 | 230 | ABSENT | Fields: CADCRAFT_FIELD xdata, evaluation on load/update, attribute/table/text fields (~230). |
| CAD-033 | hosted-client | 1/1 | 212 | ABSENT | Studio hosted connector: createHostedClient, caps/levels, scrubber, relay frames (212). |
| CAD-034 | register | 1/1 | 205 | ABSENT | Multi-scan registration: ICP, rigid fit, eigensolver, normals, transforms (~205). |
| CAD-035 | acis-cad | 1/1 | 200 | ABSENT | CadCraft ACIS: keep 3DSOLID/REGION/BODY on Doc, plan wireframe meshes, DXF keep, save back (200). |
| CAD-036 | bomzones-cad | 1/1 | 200 | ABSENT | BOM by zones: zone polylines + label texts, BOM record xdata, table refresh, commands (~200). |
| CAD-037 | pdfimport-curves | 1/1 | 200 | ABSENT | PDF path → lines/arcs/ellipses/splines conversion (~200). |
| CAD-038 | maplayers | 1/1 | 200 | PARTIAL | CadCraft maplayers integration + layer model/warping glue; egui dialog replaces DOM (~200). |
| CAD-039 | agents | 1/1 | 120 | PARTIAL | AI tool suite ported except SVG/USD context & live-element helpers (~120). |

## modelcraft (28 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| MOC-001 | print-split | 1/3 | 281 | PARTIAL | All 33 unmatched fns are genuine (no other Rust code does splitting/connectors): splitForPrint 296, teethMake 83 + teethProfile/teethSizes,  |
| MOC-002 | print-split | 2/3 | 281 | PARTIAL | All 33 unmatched fns are genuine (no other Rust code does splitting/connectors): splitForPrint 296, teethMake 83 + teethProfile/teethSizes,  |
| MOC-003 | print-split | 3/3 | 281 | PARTIAL | All 33 unmatched fns are genuine (no other Rust code does splitting/connectors): splitForPrint 296, teethMake 83 + teethProfile/teethSizes,  |
| MOC-004 | model | 1/1 | 360 | PARTIAL | Genuine: followMeMany 87 (multi-face sweep — Rust follow_me is single-face only), divide cluster dividePlan 41 + resegmentCurve 39 + divideE |
| MOC-005 | block-build | 1/1 | 347 | ABSENT | Build from blocks (0.13 MW.112) + brick building: fillGrid 75 (ray-winding fill on a cell grid; MAX_CELLS 200), layBricks 84 (courses/bond/c |
| MOC-006 | channel-route | 1/1 | 308 | ABSENT | Cable channel through a solid: routeChannel 62 (A* over fillGrid free cells, depth-weighted), depths 53, findWay 44, cutChannel 40, unbend 3 |
| MOC-007 | usd-modelcraft | 1/1 | 274 | ABSENT | 0.7 XF.9 + XF.2 ModelCraft ↔ OpenUSD: saveUsd 65 (native defs/placements/paints/lamps/scenes + cadcraft: attrs for exact round-trip), openUs |
| MOC-008 | mold-solid | 1/1 | 252 | ABSENT | Mold from a solid: makeMold 129 (two halves with keys/pour hole/vents or open silicone pouring frame via manifold booleans), sectionArea 20, |
| MOC-009 | lamp-solid | 1/1 | 237 | ABSENT | 0.15 lamp shade + night light: shadeSolid 33 (shade with fitter ring on spokes; vase body/cross-section), nightSolids 43 (base with pocket/n |
| MOC-010 | photo-match | 1/1 | 229 | ABSENT | 0.14 match-photo: solvePhotoMatch 187 (vanishing points of 2–3 orthogonal pairs, focal/35mm, scale/distance, projectSolved), pairInfo 20, fo |
| MOC-011 | scatter-copies | 1/1 | 227 | ABSENT | Scatter copies: scatterRandom 47 (seeded mulberry, minDist, thick/pattern), scatterSpiral 30, scatterSunflower 13, vary 28 (size/turn/tilt/r |
| MOC-012 | comp-attrs | 1/1 | 222 | ABSENT | 0.16 component attributes + formulas: evaluator 90 (formula scope attr list + model variables, ternary/compare, length/number/choice/axis ty |
| MOC-013 | agents | 1/1 | 215 | PARTIAL | 0.7 AS.5/AS.6 + 0.16 tools missing: faces_list, materials_list, push_pull, paint, group_make, scene_add, scene_show, mesh_add, modifiers_lis |
| MOC-014 | openings | 1/1 | 205 | ABSENT | Components cut their own opening (def.stands.cut, def.cuts): syncOpenings 47 (after every change; hole in wall face + parallel face with jam |
| MOC-015 | infer | 1/1 | 200 | PARTIAL | localOfMesh 46 (mesh definitions in the snap scene), pickWindowTrees 66 + pickWindowAll 45 (tree-accelerated window pick over defs/edges/mes |
| MOC-016 | render-tools | 1/1 | 197 | ABSENT | Assistant render tools: renderTools 175 (registers render_still/render_queue + renderSettings/renderSize + prepare hooks: scene/viewSize/set |
| MOC-017 | support-rib | 1/1 | 197 | ABSENT | Support rib: ribSolid 75 (closed solid wall+foot+teeth, no boolean), wallTop 40, ribLine 34 (principal direction/shift), ribs 18, ribProfile |
| MOC-018 | scale-zones | 1/1 | 196 | ABSENT | Protected zones (group placement zone:true): mapVerts 61 (zone block moves rigidly, edges cut at box), scaleSel 31, mapInst 27, findZones 21 |
| MOC-019 | four-views | 1/1 | 191 | ABSENT | 0.14 MW.282: shadeView 102 (AO from depth + outline/crease from packed normals), planViews 48 (2×2 grid, common parallel scale, corner view, |
| MOC-020 | shapes-shelf-nametag | 1/1 | 190 | ABSENT | Name tag logo: darkRuns 30, svgLogo 26 (SVG filled paths, white cuts out), logoCross 26, subpaths 25, tagPieces 24, imageLogo 17 (PNG/JPEG d |
| MOC-021 | print-hollow | 1/1 | 188 | ABSENT | Hollow to wall thickness: fieldCavity 83 (SDF grid + marching tetrahedra), offsetCavity 31 (exact inward corner offset with spike/flip/cross |
| MOC-022 | mesh-parts-mc | 1/1 | 182 | ABSENT | mountMeshParts 175 installs ModelCraft's Separate loose pieces / Separate selection / Combine meshes: look/takes/meshes validation (stacked/ |
| MOC-023 | render-mc | 1/1 | 180 | PARTIAL | Missing branches: buildMeshDef 68 (mesh-definition renders; Rust Def has no mesh), animation of mcScene (~50; frameAt/cameraAt/propsAt from  |
| MOC-024 | sheet-notes | 1/1 | 174 | ABSENT | sheet-notes.js: sectionMarks 24 (section planes seen edge-on), viewMap 22, chainSvg 22 + chainGeometry/chainOffset/chainDir (dimension chain |
| MOC-025 | picture-solid | 1/1 | 156 | ABSENT | Lithophane / relief solid: pictureSolid 105 (grid → closed solid, flat or curved round z, frame, foot), pictureGrid 26 (area-average resampl |
| MOC-026 | shapes-shelf-brick | 1/1 | 156 | ABSENT | Brick arch + cap pieces: archPiece 60 (rings of bricks, radial wedge joints, raked faces, cell grid → solid), archLayout 22, openingPiece 17 |
| MOC-027 | component-kinds-mc | 1/1 | 146 | ABSENT | api.components.addKind, Place tool per kind, rebuild from inputs in a worker (BUILD_MS), inputs in Entity info: makeComponentsApi 26, cleanK |
| MOC-028 | io | 1/1 | 72 | PARTIAL | dwgEnt0/dxfEnt0 are ported as dxf_ent/dwg_ent. Missing: acisGroup 40 (ACIS bodies inside importDWG; site.rs has no ACIS, lib/io-dwg/src/acis |

## bimcraft (37 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| BIM-001 | family-model | 1/2 | 386 | ABSENT | 0.6 DC.114 IFC families: IfcGroup ObjectType Family + CadCraft_Family / CadCraft_FamilySize psets, recipe JSON (params/formulas, solids box/ |
| BIM-002 | family-model | 2/2 | 386 | ABSENT | 0.6 DC.114 IFC families: IfcGroup ObjectType Family + CadCraft_Family / CadCraft_FamilySize psets, recipe JSON (params/formulas, solids box/ |
| BIM-003 | family-edit | 1/2 | 312 | ABSENT | 0.6 DC.114 family recipe editor: parameters/usesOf, solids/booleans/connectors/points, handles and drag solving through formulas, expression |
| BIM-004 | family-edit | 2/2 | 312 | ABSENT | 0.6 DC.114 family recipe editor: parameters/usesOf, solids/booleans/connectors/points, handles and drag solving through formulas, expression |
| BIM-005 | drafting | 1/2 | 290 | ABSENT | 0.6 DC.117 drafting lines and hatch regions: IfcAnnotation (ObjectType Drafting, FootPrint curve set), IfcAnnotationFillArea + hatching styl |
| BIM-006 | drafting | 2/2 | 290 | ABSENT | 0.6 DC.117 drafting lines and hatch regions: IfcAnnotation (ObjectType Drafting, FootPrint curve set), IfcAnnotationFillArea + hatching styl |
| BIM-007 | family-ops | 1/2 | 285 | ABSENT | 0.6 DC.114 family model ops: read families/sizes/elements/starter guesses, openingFamilies/unhostedFamilies, new/import/duplicate/remove fam |
| BIM-008 | family-ops | 2/2 | 285 | ABSENT | 0.6 DC.114 family model ops: read families/sizes/elements/starter guesses, openingFamilies/unhostedFamilies, new/import/duplicate/remove fam |
| BIM-009 | analysis-bim | 1/2 | 258 | ABSENT | 0.6 LC.4 frame analysis of an IFC model: beam/column/brace reading (single extrusion, profiles I/U/L/T/rect/circle/arbitrary, materials, sec |
| BIM-010 | analysis-bim | 2/2 | 258 | ABSENT | 0.6 LC.4 frame analysis of an IFC model: beam/column/brace reading (single extrusion, profiles I/U/L/T/rect/circle/arbitrary, materials, sec |
| BIM-011 | agents | 1/2 | 240 | ABSENT | 0.6 DF.25 + 0.12 assistant/control tool definitions: modelTools 396 (tool schemas + handlers for describe/list/add/edit/massing/phases/regul |
| BIM-012 | agents | 2/2 | 240 | ABSENT | 0.6 DF.25 + 0.12 assistant/control tool definitions: modelTools 396 (tool schemas + handlers for describe/list/add/edit/massing/phases/regul |
| BIM-013 | wall-shape | 1/2 | 232 | ABSENT | 0.9 WT.6 wall Shape tools: CadCraft_Wall Profile JSON, AttachTop/AttachBase, Slant, ShapeKey, shaped body, wall openings (CadCraft_Opening K |
| BIM-014 | wall-shape | 2/2 | 232 | ABSENT | 0.9 WT.6 wall Shape tools: CadCraft_Wall Profile JSON, AttachTop/AttachBase, Slant, ShapeKey, shaped body, wall openings (CadCraft_Opening K |
| BIM-015 | cost5d | 1/2 | 222 | ABSENT | 0.8 EG.17 5D cost: price rows JSON/CSV and TakeoffCraft rates, priceItems by qty, task costs on the 4D schedule, spread profiles, cash-flow  |
| BIM-016 | cost5d | 2/2 | 222 | ABSENT | 0.8 EG.17 5D cost: price rows JSON/CSV and TakeoffCraft rates, priceItems by qty, task costs on the 4D schedule, spread profiles, cash-flow  |
| BIM-017 | analytical-ifc | 1/2 | 221 | ABSENT | 0.14 MW.388 analytical model inside the IFC: IfcStructuralAnalysisModel 'CadCraft analytical model' (LOADING_3D), members/connections via If |
| BIM-018 | analytical-ifc | 2/2 | 221 | ABSENT | 0.14 MW.388 analytical model inside the IFC: IfcStructuralAnalysisModel 'CadCraft analytical model' (LOADING_3D), members/connections via If |
| BIM-019 | views-model | 1/2 | 214 | ABSENT | 0.6 DF.19 BIM view model: plan views (view range, crop, template, plan regions), sheets + sheet positions, callouts (save/read/delete, callo |
| BIM-020 | views-model | 2/2 | 214 | ABSENT | 0.6 DF.19 BIM view model: plan views (view range, crop, template, plan regions), sheets + sheet positions, callouts (save/read/delete, callo |
| BIM-021 | wall-adopt | 1/2 | 207 | ABSENT | Adopting a foreign straight wall: inspect/joinCheck, axisEnds, wall body/profile, wall type + common psets, thickness, halfSpace/extrusion,  |
| BIM-022 | wall-adopt | 2/2 | 207 | ABSENT | Adopting a foreign straight wall: inspect/joinCheck, axisEnds, wall body/profile, wall type + common psets, thickness, halfSpace/extrusion,  |
| BIM-023 | pdf-vector | 1/2 | 206 | ABSENT | 0.7 D7.24 PDF vector content for PDFATTACH/PDFIMPORT: pdf.js page shapes, pattern/line families, cell marks/segments, shading, images, clipp |
| BIM-024 | pdf-vector | 2/2 | 206 | ABSENT | 0.7 D7.24 PDF vector content for PDFATTACH/PDFIMPORT: pdf.js page shapes, pattern/line families, cell marks/segments, shading, images, clipp |
| BIM-025 | elec-circuits | 1/1 | 390 | ABSENT | 0.12 FX.480 circuits as IFC objects: panels/breakers/cables/devices, read/write/removeCircuits, panel schedule, load/wire-size/voltage-drop  |
| BIM-026 | libitem | 1/1 | 370 | PARTIAL | Missing 0.6+/0.14 library: check* validators component 67, plant 47, dynamic 42, data block 41, kit 34, type block 30, barrier 16 (~277); va |
| BIM-027 | fbx-write | 1/1 | 348 | ABSENT | 0.13 ORS5.2 FBX binary writer 7.4: meshes, materials, node tree; writeFbx 316 is one function + writeProp 26 + 4 tiny helpers. |
| BIM-028 | model-openings | 1/1 | 330 | PARTIAL | Missing: library openings adoptLibraryOpenings 41 / libraryBody 23 / libraryOf 12 / openingFit 5 (~90); niches readNiches 25 / updateNiche 3 |
| BIM-029 | place-agents | 1/1 | 327 | ABSENT | 0.12 #1981 building-element placement tools for assistants/scripts (columns, stairs, roofs, ...), spread into agents.js modelTools; DOM-free |
| BIM-030 | res-sheets | 1/1 | 320 | PARTIAL | Missing newer sheet content: sheet marks/own blocks/arrangeSheet/sideWidth/handItems/titleRevisions/bubble/northArrow/offeredScales (sheetMa |
| BIM-031 | plan-annos | 1/1 | 318 | ABSENT | 0.12.2 FX.717 plan annotations: dimensions between points, chained/angular dims, spot levels, text/leaders; IfcAnnotation + CadCraft_PlanAnn |
| BIM-032 | elev-edit | 1/1 | 314 | ABSENT | 0.9 SU.1123 editing in elevation/section views: view plane coordinates, kinds/items, move beams/slabs/openings/walls, column ends, stair top |
| BIM-033 | model-trace | 1/1 | 309 | ABSENT | 0.6 DF.23 trace a drawing to walls: DWG/DXF lines/polylines on layers to walls, block inserts to doors/windows, drawing kept as reference un |
| BIM-034 | mep-calc | 1/1 | 300 | ABSENT | 0.8 EG.1/2/4 Calculations pane: runsOfSystem/endpointOf model reads, calcPipes 58, calcDucts 69, calcCarriers 23, readLuminaires 24, roomsOf |
| BIM-035 | model-ops | 1/1 | 280 | PARTIAL | Missing 0.14/0.16 additions: opening styles save/edit/copy/delete/importOpeningStyles/restyle/restyleIn/usersOf (~100: model-ops + opening-s |
| BIM-036 | res-stair | 1/1 | 200 | PARTIAL | Missing 0.6-0.14: spiral 26 + curved 43 kinds (0.14 MW.523), U-turn winders uWinders 44 + winderFigures 15, built modes folded/cantilever/st |
| BIM-037 | render-bim | 1/1 | 150 | PARTIAL | Scene assembly (sceneNow, bimDoorScene, paintedGroups, meshesOf, bimColors, bimLamps) is replaced by the egui renderer; domain parts absent: |

## civilcraft (22 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| CIV-001 | landxml | 1/2 | 350 | PARTIAL | Missing: coordinate-geometry rounding-fit cluster `fitRoundedCoordGeom`/`readCoordGeom`/`coordGeom*` (~624 ln, new writer-rounding feature); |
| CIV-002 | landxml | 2/2 | 350 | PARTIAL | Missing: coordinate-geometry rounding-fit cluster `fitRoundedCoordGeom`/`readCoordGeom`/`coordGeom*` (~624 ln, new writer-rounding feature); |
| CIV-003 | geotech | 1/1 | 376 | ABSENT | Geotechnical suite (0.8 EG.9): USCS soils, boring logs (clean/SVG/plan/profile), SPT corrections, slope stability (Bishop simplified + ordin |
| CIV-004 | parcels | 1/1 | 330 | PARTIAL | Missing: `rightOfWay` strip along alignment (110 ln), `joinRings`/`joinParcels` (52), member handling (`cleanMembers`, `memberLines`, `takeA |
| CIV-005 | eg-agent | 1/1 | 323 | ABSENT | Round-2 AI/MCP tools (0.8 EG.69/70/71/63/12/39). Single function `egTools` = 323 of 327 ln. Needs backing `earthwork.js`, `route.js`, `deten |
| CIV-006 | ifc-civil-model | 1/1 | 310 | ABSENT | IFC export model gatherer (0.7.1 71.24): segments, corridors, track/course solids, walls, plants, mesh surfaces, predefined types. |
| CIV-007 | erosion | 1/1 | 270 | ABSENT | Erosion & sediment control measures (0.14 MW.139): kinds, records, quantities, plan/3D drawing, schedule. |
| CIV-008 | site3d-landscape | 1/1 | 230 | ABSENT | 0.7.1 71.19 3D road body from corridor sections, hardscape meshes, plant instances/protos, pick instances. |
| CIV-009 | ifc-civil-corridors | 1/1 | 224 | ABSENT | IFC corridor entities (carriageway/pavement/shoulder/rail/ballast, cut/fill, sidewalk, terrain, vegetation). One function. |
| CIV-010 | river-structures | 1/1 | 221 | ABSENT | 0.8 SU.957 culverts, bridges, junctions, network solve. |
| CIV-011 | measure-tools | 1/1 | 219 | ABSENT | 0.12 SU.2032 two-point 3D measure, station/offset/elevation along any line, plan label records and rendering. |
| CIV-012 | river-solve | 1/1 | 216 | ABSENT | 0.8 SU.957 standard-step method: supercritical/subcritical/mixed profiles, critical/normal depth, losses, Brent solver. |
| CIV-013 | drawing-arcs | 1/1 | 215 | ABSENT | 0.15 FX.1075 Drawing tab geometry: tangent arc, fillet between elements, circle by radius/2/3 points, conics, trim. Companion `drawing.js` a |
| CIV-014 | ifc-native | 1/1 | 215 | ABSENT | 0.7.1 71.27 paired `.ifc` + `.civilcraft.json` save: SHA-256 entity/JSON hashes, gzip+base64 embed, reconcile/diff. |
| CIV-015 | featureline-pi | 1/1 | 212 | ABSENT | 0.12 SU.2168 control-polygon PI editing: nodes<->vertices, tangent curve creation, radius constraints, broken-back detection. |
| CIV-016 | ifc-civil | 1/1 | 211 | ABSENT | 0.7.1 71.24 whole-project IFC export through cc-ifc schema table. |
| CIV-017 | river | 1/1 | 211 | ABSENT | 0.8 SU.957 river centreline, cross sections, zones, levees/ineffective areas, structures data model. |
| CIV-018 | asbuilt | 1/1 | 210 | ABSENT | As-built check: surveyed vs design levels/offsets against tolerances, drain/pipe fall checks, CSV and sheets. |
| CIV-019 | detention | 1/1 | 189 | ABSENT | 0.8 EG.12: SCS/rational hydrographs, stage-storage, outlet structures, Modified Puls routing, checks. |
| CIV-020 | civil-agent | 1/1 | 185 | PARTIAL | Missing 8 tools (0.7 AS.3): `parcels_list`, `surface_volume`, `profile_sample`, `points_add`, `landxml_export`, `usd_export`, `project_save` |
| CIV-021 | parcel-styles | 1/1 | 180 | ABSENT | 0.15 parcel styles: fill/hatch pattern with angle/spacing, line/label settings, ACI/true colour, scene items and swatches. |
| CIV-022 | site3d | 1/1 | 130 | PARTIAL | Missing the 0.7.1+ scene content: road/hardscape/plant instances (`site3d-landscape`), creased normals + cut-fill meshes (`creaseNormals`, ` |

## detailcraft (22 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| DET-001 | rc-ui | 1/2 | 219 | ABSENT | Concrete tab, concrete element properties, reinforcement shop drawings window (+ rc/sheets.js logic: elementSheet, bendingSheets). |
| DET-002 | rc-ui | 2/2 | 219 | ABSENT | Concrete tab, concrete element properties, reinforcement shop drawings window (+ rc/sheets.js logic: elementSheet, bendingSheets). |
| DET-003 | agents | 1/1 | 266 | PARTIAL | Missing 21 tools (~266 ln): footing_congestion, footing_check, pile_group_check, retaining_wall_check, framing_panels, framing_panel_add, co |
| DET-004 | plate-ui | 1/1 | 263 | ABSENT | Plate by outline (picked or typed points), edit a plate's points, tapered welded I-beam tool and sizes, welding parts into one assembly. |
| DET-005 | plant-ui | 1/1 | 259 | ABSENT | Plant panel and dialogs (rack/platform/guard/ladder), model `plant` records, placing plant members with gen tags, Connect it (autopilot). |
| DET-006 | foundation-ui | 1/1 | 240 | ABSENT | Foundation tab: soil description, column loads per footing (typed or from Analysis reactions), foundation checks with clauses and problems. |
| DET-007 | weld-list | 1/1 | 190 | ABSENT | Weld list + QC (execution class EXC1-4, treatments per connection/assembly/project), spot welds (state.spotWelds), spot CSV parse, plate sna |
| DET-008 | foundation | 1/1 | 183 | PARTIAL | Missing: flexibleMat (mat as plate on springs) 102, checkWallFooting 79, lam0 2 (+ interp used by flexible mat) = the 183 unmatched. gaps D3 |
| DET-009 | drawings | 1/1 | 170 | PARTIAL | Missing: field sheets (fieldSheets 55, detailView 35, fieldWeld 12, leaderSpot 11) and stair sheets (stairSheet 52, treadDetailOf 5; 0.10 SU |
| DET-010 | erection-ui | 1/1 | 168 | ABSENT | Erection tab: crane and load chart entry, picks table (weight, radius, chart share, minute), save offline HTML erection movie. |
| DET-011 | weld-ui | 1/1 | 160 | ABSENT | Welds tab (execution class, treatments, weld list, spot welds from CSV) and the weld blocks of the Properties panel. |
| DET-012 | viewports-four | 1/1 | 146 | ABSENT | Multi-view 2x2 (one live 3D view moved into its quadrant + three 2D panes, redraw chaining), layout presets, pane activation. |
| DET-013 | corbel | 1/1 | 130 | ABSENT | Concrete corbel checked to ACI 318-19 16.5 (clean/check/drawing; checkCorbel 58, corbelDrawing 43) - MW.1055. |
| DET-014 | autopilot | 1/1 | 124 | ABSENT | Connection autopilot (EG.73): propose connections per joint with reasons, apply in one undo step, problems list, EN bolt count (boltFor / si |
| DET-015 | prep-ui | 1/1 | 105 | ABSENT | Plate edge prep UI: pick edge, type/angle/land/gap/side, cones, table, CSV/JSON, NC/DXF note lines. |
| DET-016 | free-ui | 1/1 | 102 | ABSENT | Free tools: place a loose bolt (or anchor rod) and a spot weld on a plate face, undo, stored via addBolt/removeBolts/addSpotWelds/removeSpot |
| DET-017 | prep | 1/1 | 102 | ABSENT | 0.16 plate edge preps: cleanPrep/cleanCone/coneProblem/prepProblem, edge geometry, partPreps/partCones, mirrorPreps, prepRows, prepCsv, prep |
| DET-018 | ifc-outline | 1/1 | 97 | ABSENT | 0.16 IFC outline reader: IfcPolyline, IfcIndexedPolyCurve with line + three-point arc segments, IfcCircle, IfcCompositeCurve; arcs over half |
| DET-019 | nest-splice | 1/1 | 97 | ABSENT | 0.16 rebar splicing: spliceZones (safe zones clear of holes/copes/welded parts), spliceBars (limits max/room/min/per/long, tooLong, cut segm |
| DET-020 | joint-check-ui | 1/1 | 87 | ABSENT | Connection check block in connection props (typed forces, component table), Check connections in the Analysis tab (forces from solved frame) |
| DET-021 | conn-templates-ui | 1/1 | 84 | ABSENT | Templates block for one connection or several of one type; plan use; template file/localStorage; the storage half is browser-only. |
| DET-022 | model | 1/1 | 60 | PARTIAL | Missing (~60 genuine of 74): modelFromImport 37 (built model from an add-on importer's members/holes/cuts - depends on addons), importLossCo |

## partcraft (46 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| PAR-001 | ws-manufacture | 1/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-002 | ws-manufacture | 2/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-003 | ws-manufacture | 3/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-004 | ws-manufacture | 4/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-005 | ws-manufacture | 5/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-006 | ws-manufacture | 6/6 | 380 | ABSENT | Manufacture workspace (CAM): part.studies.manufacture, Operations/Setup/Tools panels, picking, simulation, playback, post |
| PAR-007 | sheet-mesh | 1/5 | 346 | ABSENT | sheet metal mesh kernel: sheetbase, sheetflange, sheetcontour, sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetseam, sheetjoin, |
| PAR-008 | sheet-mesh | 2/5 | 346 | ABSENT | sheet metal mesh kernel: sheetbase, sheetflange, sheetcontour, sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetseam, sheetjoin, |
| PAR-009 | sheet-mesh | 3/5 | 346 | ABSENT | sheet metal mesh kernel: sheetbase, sheetflange, sheetcontour, sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetseam, sheetjoin, |
| PAR-010 | sheet-mesh | 4/5 | 346 | ABSENT | sheet metal mesh kernel: sheetbase, sheetflange, sheetcontour, sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetseam, sheetjoin, |
| PAR-011 | sheet-mesh | 5/5 | 346 | ABSENT | sheet metal mesh kernel: sheetbase, sheetflange, sheetcontour, sheetmiter, sheethem, sheetjog, sheetbend, sheetcorner, sheetseam, sheetjoin, |
| PAR-012 | hardware | 1/3 | 368 | ABSENT | Printed hardware feature data (0.13 MW.30): standoff/clip/hinge kinds, facts/problems, defaults, readHardware (178), deps |
| PAR-013 | hardware | 2/3 | 368 | ABSENT | Printed hardware feature data (0.13 MW.30): standoff/clip/hinge kinds, facts/problems, defaults, readHardware (178), deps |
| PAR-014 | hardware | 3/3 | 368 | ABSENT | Printed hardware feature data (0.13 MW.30): standoff/clip/hinge kinds, facts/problems, defaults, readHardware (178), deps |
| PAR-015 | form | 1/3 | 360 | PARTIAL | form cage editing/subdivision: subdivide, limitPoint, tangentNormal, quadPatch, patches, edgeLoop, ringWalk, insertEdgeLoop, extrudeFaces, w |
| PAR-016 | form | 2/3 | 360 | PARTIAL | form cage editing/subdivision: subdivide, limitPoint, tangentNormal, quadPatch, patches, edgeLoop, ringWalk, insertEdgeLoop, extrudeFaces, w |
| PAR-017 | form | 3/3 | 360 | PARTIAL | form cage editing/subdivision: subdivide, limitPoint, tangentNormal, quadPatch, patches, edgeLoop, ringWalk, insertEdgeLoop, extrudeFaces, w |
| PAR-018 | cam-paths | 1/3 | 359 | ABSENT | 2.5-axis toolpaths: opContour (157), opPocket (71), opDrill (63), opFace (53), opAdaptive, opChamfer, generateProgram (99), canned cycles, t |
| PAR-019 | cam-paths | 2/3 | 359 | ABSENT | 2.5-axis toolpaths: opContour (157), opPocket (71), opDrill (63), opFace (53), opAdaptive, opChamfer, generateProgram (99), canned cycles, t |
| PAR-020 | cam-paths | 3/3 | 359 | ABSENT | 2.5-axis toolpaths: opContour (157), opPocket (71), opDrill (63), opFace (53), opAdaptive, opChamfer, generateProgram (99), canned cycles, t |
| PAR-021 | print-split | 1/3 | 310 | PARTIAL | splitForPrint (296), connectors peg/key/dovetail/dowel/magnet/jigsaw/teeth, teethMake (83), sampleSection (74), jigsawTry (47), orientForBed |
| PAR-022 | print-split | 2/3 | 310 | PARTIAL | splitForPrint (296), connectors peg/key/dovetail/dowel/magnet/jigsaw/teeth, teethMake (83), sampleSection (74), jigsawTry (47), orientForBed |
| PAR-023 | print-split | 3/3 | 310 | PARTIAL | splitForPrint (296), connectors peg/key/dovetail/dowel/magnet/jigsaw/teeth, teethMake (83), sampleSection (74), jigsawTry (47), orientForBed |
| PAR-024 | drawing | 1/3 | 300 | PARTIAL | 0.16 composeSheetIn (multi-sheet, view names, breaks, codes, line colours, rev-table columns, units); meshAddedViews/cutByParts/cutOutline/o |
| PAR-025 | drawing | 2/3 | 300 | PARTIAL | 0.16 composeSheetIn (multi-sheet, view names, breaks, codes, line colours, rev-table columns, units); meshAddedViews/cutByParts/cutOutline/o |
| PAR-026 | drawing | 3/3 | 300 | PARTIAL | 0.16 composeSheetIn (multi-sheet, view names, breaks, codes, line colours, rev-table columns, units); meshAddedViews/cutByParts/cutOutline/o |
| PAR-027 | viewcube | 1/2 | 400 | PARTIAL | view-cube widget: mountViewCube (452), mountAxisIcon (54), pickTarget, letterAt, keyStep, animateView, viewFromLetter, compass/axis icon, pl |
| PAR-028 | viewcube | 2/2 | 400 | PARTIAL | view-cube widget: mountViewCube (452), mountAxisIcon (54), pickTarget, letterAt, keyStep, animateView, viewFromLetter, compass/axis icon, pl |
| PAR-029 | swmacro | 1/2 | 393 | ABSENT | SolidWorks VBA macro export: partToSwb, VBA library, sketches/relations/dimensions, equations, suppressed states, rollback bar, notes |
| PAR-030 | swmacro | 2/2 | 393 | ABSENT | SolidWorks VBA macro export: partToSwb, VBA library, sketches/relations/dimensions, equations, suppressed states, rollback bar, notes |
| PAR-031 | ws-script | 1/2 | 387 | ABSENT | Script workspace: cs-client/cs-worker/cs-vm, editor, console/REPL, Variables, Library, Shown list, dock, part.studies.script reader |
| PAR-032 | ws-script | 2/2 | 387 | ABSENT | Script workspace: cs-client/cs-worker/cs-vm, editor, console/REPL, Variables, Library, Shown list, dock, part.studies.script reader |
| PAR-033 | cs-lib-linalg | 1/2 | 384 | ABSENT | CraftScript linear algebra builtins: dense/sparse tensors, LU/Cholesky/QR/eig, CSRMUL/solvers, PCG/AMG, symEigen, envelopeCholesky, bicgstab |
| PAR-034 | cs-lib-linalg | 2/2 | 384 | ABSENT | CraftScript linear algebra builtins: dense/sparse tensors, LU/Cholesky/QR/eig, CSRMUL/solvers, PCG/AMG, symEigen, envelopeCholesky, bicgstab |
| PAR-035 | ws-illustrate | 1/2 | 376 | ABSENT | Illustrate workspace: manuals (illustrate/manual.js, scene3d overlay), annotate, dope sheet, pictures/video, capture, export, manual undo/re |
| PAR-036 | ws-illustrate | 2/2 | 376 | ABSENT | Illustrate workspace: manuals (illustrate/manual.js, scene3d overlay), annotate, dope sheet, pictures/video, capture, export, manual undo/re |
| PAR-037 | brep | 1/2 | 376 | ABSENT | OpenCascade exact kernel: regenerateBrep, meshBody, edgeFeature, profileCurves, profileFaces, STEP read/export, topology naming |
| PAR-038 | brep | 2/2 | 376 | ABSENT | OpenCascade exact kernel: regenerateBrep, meshBody, edgeFeature, profileCurves, profileFaces, STEP read/export, topology naming |
| PAR-039 | tetmesh | 1/2 | 370 | ABSENT | tetrahedral meshing by isosurface stuffing: BCC lattice, size field, buildBVH(142), stuffOnce(170), bisectRefine, toT10, finishMesh |
| PAR-040 | tetmesh | 2/2 | 370 | ABSENT | tetrahedral meshing by isosurface stuffing: BCC lattice, size field, buildBVH(142), stuffOnce(170), bisectRefine, toT10, finishMesh |
| PAR-041 | brep-bodies | 1/2 | 343 | ABSENT | exact-kernel body tools: body tracking, Combine (BRepAlgoAPI Fuse/Cut/Common), Move/Copy body, Scale body, path pattern, body copies, face-n |
| PAR-042 | brep-bodies | 2/2 | 343 | ABSENT | exact-kernel body tools: body tracking, Combine (BRepAlgoAPI Fuse/Cut/Common), Move/Copy body, Scale body, path pattern, body copies, face-n |
| PAR-043 | gear-math | 1/2 | 336 | ABSENT | gear geometry: gearDims, cycFlank, outline, rackOutline, ringOutline, bevel/crown/worm/wheel outlines & problems, boreLoop, gearReadout, mat |
| PAR-044 | gear-math | 2/2 | 336 | ABSENT | gear geometry: gearDims, cycFlank, outline, rackOutline, ringOutline, bevel/crown/worm/wheel outlines & problems, boreLoop, gearReadout, mat |
| PAR-045 | hardware-mesh | 1/2 | 308 | ABSENT | hardware solids: installHardwareMesh (556), pocketWalls, castWall, sideBySide (standoff/clip/hinge meshes) |
| PAR-046 | hardware-mesh | 2/2 | 308 | ABSENT | hardware solids: installHardwareMesh (556), pocketWalls, castWall, sideBySide (standoff/clip/hinge meshes) |

## markupcraft (15 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| MRK-001 | base-content | 1/2 | 280 | ABSENT | Page content tool engine (0.6 DF.14): content-stream read into operator objects (path/clip/text/image/form/shading), objectEdits/transformEd |
| MRK-002 | base-content | 2/2 | 280 | ABSENT | Page content tool engine (0.6 DF.14): content-stream read into operator objects (path/clip/text/image/form/shading), objectEdits/transformEd |
| MRK-003 | base-ui | 1/2 | 270 | ABSENT | Page content tool UI: pick Shapes/Pictures/Text, shift-click/box select, move/resize/recolor/lw/delete, undo/put-back, copy/cut/paste/duplic |
| MRK-004 | base-ui | 2/2 | 270 | ABSENT | Page content tool UI: pick Shapes/Pictures/Text, shift-click/box select, move/resize/recolor/lw/delete, undo/put-back, copy/cut/paste/duplic |
| MRK-005 | base-edit | 1/1 | 344 | ABSENT | Edits to page content as data: cleanBase (untrusted), withMove/Patch/Delete/Added/Nodes/Picture, buildWorking (working copy from original by |
| MRK-006 | areacopy-ui | 1/1 | 232 | ABSENT | Copy area tool UI: rectangle/ellipse/freeform drag, bar (shape, Include markups, resolution screen/150/300 dpi, Copy, Copy as overlay tint/o |
| MRK-007 | base-lex | 1/1 | 178 | ABSENT | Content-stream lexer: tokens num/name/str/hex/bool/null/arr/dict/kw with byte ranges, inline images, parseOps (S/E per op, problems), writeO |
| MRK-008 | tasks-ui | 1/1 | 155 | PARTIAL | Missing Notes-tab UI in egui (~155 of 273): redline answers (116–128), permit CSV -> notes (129–147), progress rows -> notes (148–166), HAZO |
| MRK-009 | base-fonts | 1/1 | 155 | ABSENT | Font info for page text editing: base name/subtype/subset/twoByte, codes(bytes), text(bytes), width(code), have(char->code), encode(str)->{b |
| MRK-010 | pages | 1/1 | 118 | PARTIAL | Missing 118: replacePages 60 (FX.848: replace a run of pages with another PDF's pages, page-for-page or first-for-first; carry /MarkupCraftS |
| MRK-011 | notes-ui | 1/1 | 110 | PARTIAL | Missing in egui (~110 of 287): pasteboard boardBox/showBoard/placeSnapshot (lines 200–238), paintTags note/private tags on the sheet (239–29 |
| MRK-012 | pointer-ui | 1/1 | 90 | PARTIAL | Missing on the MarkupCraft sheet view: the touch path of pointer-ui (lines 15–110: two-finger pinch-zoom about the hands' midpoint, deferred |
| MRK-013 | layers-ui | 1/1 | 79 | ABSENT | Layers panel UI: list in the Sheets panel, show/hide, lock/unlock, rename, colour swatch, make current, No layer; layer colour model (cleanL |
| MRK-014 | blank-ui | 1/1 | 68 | ABSENT | New blank set dialog UI: paper, orientation, grid, pages, name (Untitled-N.pdf), remembers last choices (localStorage markupcraft.blank -> p |
| MRK-015 | save-ui | 1/1 | 20 | PARTIAL | Missing: saveClean (188–207, 'Save a clean copy': markups without notes/private notes/pasteboard items, download). Engine `cc_markup::notes: |

## takeoffcraft (3 slices)

| id | module | slice | est lines | class | feature |
|---|---|---|---:|---|---|
| TAK-001 | agents | 1/1 | 260 | PARTIAL | Missing 18 tools: marks_select, items_add, marks_add, legend_open, legend_count_start/status/result/add, prices_list/prices_apply, supply_ch |
| TAK-002 | model | 1/1 | 70 | PARTIAL | Missing: openings/junctions/opening-head wall-area chain (wallArea 5 + integration ~29), measurement-method glue readMethod/methodOf/wallRul |
| TAK-003 | export | 1/1 | 55 | PARTIAL | Missing leveling worksheet, sign-off text lines, custom columns, newer row-note variants. |
