# CadCraft in Rust: one page

Stage: M5 done (speed debt, the m3d 3D kernel); the M7/M8 engines done ahead of plan (cc-ifc, cc-manifold booleans,
cc-skp, all at parity); M6 ModelCraft in progress (3D viewport live at https://rust.getcadcraft.com/?demo3d, unlisted).
Plan: [docs/roadmap.md](docs/roadmap.md).

## Headline numbers

**DWG reading (cc-dwg, `lib/io-dwg`) vs the CadCraft 0.5 JavaScript `readDwg`** — 2026-10-16, `tools/fork-parity`
`bench.mjs` (warm, best of 5, engine call on in-memory bytes, same machine; shared 8-core VM under load ~4.5, so
medians are noisy). Parity = whole-model JSON against the JS reference (kit tolerance abs 1e-9 / rel 1e-12).

| File | Version | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---|---:|---:|---:|---:|---|
| example-2007.dwg | AC1015 (R2000) | 0.64 | 18.7 | 7.21 | 2.60× | same |
| blocks-and-tables-imperial.dwg | AC1015 (R2000) | 0.63 | 68.2 | 16.3 | 4.18× | same |
| example-2010.dwg | AC1015 (R2000) | 0.63 | 32.0 | 7.69 | 4.16× | same |
| example-2000.dwg | AC1015 (R2000) | 0.55 | 41.9 | 12.4 | 3.39× | same |
| kitchen-equipment-r2000.dwg | AC1015 (R2000) | 0.55 | 52.4 | 17.6 | 2.97× | same |
| kitchen-equipment.dwg | AC1015 (R2000) | 0.55 | 62.2 | 24.0 | 2.59× | same |
| example-2010.dwg | AC1021 (R2007) | 0.43 | 29.3 | 8.45 | 3.46× | same |
| example-2007.dwg | AC1021 (R2007) | 0.43 | 27.1 | 9.19 | 2.95× | same |

Larger client drawings (outside the kit's corpus, not in any repo; `cadcraft-cli bench` vs `js-cli.mjs bench`, best of 5):
a 3.39 MB R2013 drawing (58,989 objects) 446 ms JS → 148 ms Rust (3.0×); a 1.66 MB floor plan 180 → 52.6 ms (3.4×).
Single-threaded Rust (`RAYON_NUM_THREADS=1`, what a web build without wasm threads gets): 249 ms and 30.6 ms (1.8–2×).

Parity: **78 / 78** corpus files match (all six versions AC1015–AC1032 + `_fixtures/objects`), plus every other DWG in
`testfiles` (13 `orig/`, 18 others incl. the client sets): 0 differing paths.

**2D viewer (M3)** — 2026-10-16. Compile step (BimCraft's `dwg-compile.js`) and DXF reader (`dxf-model.js`) at parity:
0 differences on 78 corpus DWGs, 19 client DWGs and 106 DXFs (compile output and DXF model). Compile vs JS: 3.4 MB
drawing 168 → 84 ms, 1.7 MB 32 → 22 ms.

| Measurement | Value |
|---|---|
| Web (Chromium, wasm, single thread, fat LTO + SIMD): read the sample (174 KB R2018), 6 runs | Rust 38–53 ms warm (first 119–254) vs 0.5 JS 46–90 ms warm (first 117–130) in the same browser |
| Web, M15.3 (2026-10-27, Chromium 130 headless, median of 5 fresh pages; machine under load ~50 on 32 threads): Carey 3.4 MB, first read in the page | before 1,835 ms, after **417 ms**, 0.5 JS `readDwg` 975 ms (0.53× → **2.3×**); 1.66 MB plan 376 → 189 vs 225 (0.6× → 1.2×); sample 174 KB 259 → 106 vs 158 (0.6× → 1.5×) |
| Web, M15.3: open → first frame (drop on the page → the frame showing it; JS = 0.5's open: worker read, importDwg, load, view) | Carey before 2,686 ms, after **717 ms**, JS 1,730 (0.64× → **2.4×**); 1.66 MB 845 → 495 vs 1,373 (1.6× → 2.8×); sample 273 → 336 vs 640 (1.9×); showcase house / asbuilt 245 / 193 → 285 / 219 vs 396 / 355 (1.4× / 1.6×; small files unchanged within the noise) |
| CPU side of a frame (egui + view + text layout), 3.4 MB drawing, 1600×1000 | 0.72 ms best, 0.95 ms median |
| Whole frame incl. software GPU (lavapipe) + readback, 3.4 MB drawing | 132 ms best (no hardware GPU on this server) |
| Kitchen sample, whole frame on lavapipe | 42 ms best |

**Drafting (M4)** — 2026-10-16. Parity against the frozen 0.5 JavaScript, no tolerance unless noted:

| Part | Harness (outside the repo) | Result |
|---|---|---|
| Doc + geometry (doc.js, geom.js, dims, walk, linetypes, hatch …) | `gdiff.mjs --exact` | 0 differences, ~18,000 cases per seed, seeds 1–10; doc ops 121/121 steps per seed |
| Command line + commands (LINE … TRIM, UNDO, ZOOM) | `kdiff.mjs` | 0 differences, 26 seeds, ~70,000 records |
| DWG writer (writeDwg) | `wdiff.mjs` | byte-identical 468/468 (78 files × 6 versions), 72/72 synthetic models |
| DWG import, DXF R12 read/write | `idiff.mjs` | 0 differences: 78 kit DWGs, 32 other DWGs, 110 DXFs |
| DWG save (saveDwg) 2000–2018, DXF 2000 | `idiff.mjs --save` | byte-identical, reports equal: 78/78 per version (+ other DWGs, DXFs, fixture, 15 dynamic-block variants) |

Timings (best of 5, single-threaded, same machine; JS = the 0.5 engine call in Node 24):

| File | Step | 0.5 JS (ms) | Rust (ms) | Speed-up |
|---|---|---:|---:|---:|
| kitchen-equipment.dwg (0.55 MB) | write DWG (AC1015) | 151 | 76 | 2.0× |
| 3.4 MB R2013 drawing | import (importDwg, after the read) | 350 | 179 | 2.0× |
| 3.4 MB R2013 drawing | save DWG 2018 | 856 | 592 | 1.45× (M5.1; was 1.4×) |
| 3.4 MB R2013 drawing | save DWG 2000 | 752 | 501 | 1.5× (M5.1; was 1.1×) |
| 3.4 MB R2013 drawing | save DXF 2000 | 453 | 357 | 1.26× (M5.1; was 0.7×) |

(M5.1 rows measured the same minute for both sides on a loaded machine; saves stay byte-identical on every file.)

Editing a big drawing (Rust only; the JS app has no comparable headless path): Edit on the 3.4 MB drawing = read +
import 406 ms, Doc load 325 ms; since M5.1 an edit walks only the objects it changed (display rebuild 127 → ~38 ms);
one LINE until the redrawn frame ~270 ms, most of it this server's software rasteriser.

**The 3D model kernel (M5, cc-m3d = ModelCraft's model.js)** — `mdiff.mjs --exact` (frozen JS `Model` vs `cadcraft-cli
m3d`, zero tolerance): 640/640 op records + 1,247/1,247 function cases per seed, seeds 1–10. Speed (best of 5):

| Case | 0.5 JS (ms) | Rust (ms) | Speed-up |
|---|---:|---:|---:|
| 2,000 push/pulls (100 boxes) | 2919 | 619 | 4.7× |
| 200×200 grid of lines | 8522 | 1020 | 8.4× |
| load of a 49,928-face model | 579 | 121 | 4.8× |
| 150 rectangles, 150 undos, 150 redos | 629 | 147 | 4.3× |

**Booleans (cc-manifold = Manifold 3.5.4 ported to Rust)** — identical output to the manifold-3d 3.5.4 wasm the JS uses
on 11,093 cases (9,990 random, 1,102 recorded from the IFC corpus, a 20k-triangle wall with 200 openings: same counts,
order, run ids, bit-equal floats); 1.80× the wasm natively in total, 1.59× compiled to wasm32.

**IFC (cc-ifc, `lib/io-ifc`)** — kit parity: ifc-step **118/118** (exact), ifc-geom **115/115** (booleans included).

| ifc-step | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---:|---:|---:|---:|---|
| Molio_with_URIs.ifc | 70.52 | 1638 | 217 | 7.54× | same |
| IFC_Schependomlaan_geo.ifc | 47.00 | 1120 | 143 | 7.85× | same |
| Clinic_Structural.ifc | 18.18 | 419 | 67.1 | 6.24× | same |

| ifc-geom (with booleans on both sides) | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---:|---:|---:|---:|---|
| Clinic_Structural.ifc | 18.18 | 1130 | 248 | 4.55× | same |
| Duplex_MEP_20110907.ifc | 17.04 | 800 | 101 | 7.93× | same |
| Clinic_Architectural.ifc | 12.40 | 615 | 95.1 | 6.47× | same |
| 1807_EP_AR_v18.ifc | 11.55 | 825 | 143 | 5.78× | same |
| AC20-Institute-Var-2.ifc | 10.43 | 284 | 80.1 | 3.54× | same |
| AC-20-Smiley-West-10-Bldg.ifc | 5.83 | 368 | 61.3 | 6.00× | same |

**SketchUp (cc-skp, `lib/io-skp`)** — kit parity **27/27** (canonical JSON byte-identical); 1,296 damaged copies give
the JS's output or error. Beats both cc-skp JS and OpenSKP (OpenSKP numbers from the 2026-10-15 measurement in
`docs/forks/README.md`; no build on this machine):

| File | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | OpenSKP C++ (ms) |
|---|---:|---:|---:|---:|---:|
| coedge_orientation_regression | 5.25 | 284 | 37.4 | 7.6× | 630 |
| pimeta-v2-pcb (v6) | 2.06 | 52.7 | 8.05 | 6.6× | 47 |
| slot_boundary | 0.78 | 42.7 | 4.20 | 10.2× | 34 |
| gondola_v20 | 0.74 | 46.9 | 3.31 | 14.2× | 20 |
| CAD_furniture_set_large (31 MB, outside the corpus) | 31.2 | 942–1149 | 155–200 | ≈6× | — |

**ModelCraft interaction and formats (M6)** — `tdiff.mjs --exact`: 19 sections 1,281/1,281 records, seeds 1–10
4,708/4,708; `iodiff.mjs`: 801/801 byte-identical. Infer at 1,000 cursor positions on a 50k-face model 163 → 56 ms
(2.9×), pick 36 → 19 ms; export GLB 403 → 37 ms (10.9×), STL 506 → 33 ms (15×), import SKP 5.2 MB 2,508 → 428 ms
(5.9×), import OBJ 3.6 MB 1,194 → 220 ms.

**ModelCraft panels (M6.17)** — `mcuidiff.mjs` (10 inputs × 5 seeds × 80 panel actions): 4,000 / 4,000 status messages
and 4,076 / 4,076 saved files byte-identical with 0.5. `mcuidiff.mjs --bench` (best of 3, JS / Rust ms; this server
under load, so ±30 %): m3d-50k-faces open 1,603 / 1,299, panel edits 1,893 / 206 (9×), save 287 / 18 (16×), 3D-print
check 1,894 / 523 (3.6×); coedge_orientation_regression.skp (5.5 MB) open 13,217 / 6,091 (2.2×), edits 7,777 / 494
(16×), save 1,077 / 190 (5.7×), print check 40,000 / 9,589 (4.2×); pimeta.modelcraft open 97 / 322 (0.3×: the app also
builds the view's meshes and Tools, the JS timing is parse + load only), save 7.7 / 4.4, print check 7,091 / 1,497.
S.11 (2026-11-05, workstation): pimeta open 11.1 / 11.6 with the view's meshes (1.0×; parse + load 1.3×), capilla
4.6 / 1.8 (2.6×), the 50k-face model 104 / 58 (1.8×).

**3D viewport (M6 groundwork)** — `cadcraft-shot demo3d`: 1,002,264 triangles / 83,522 instances at x = 500 000,
y = 4 000 000 draw in 284–308 ms per orbit frame on this server's software rasteriser (no GPU here); the CPU side of an
orbit frame is one uniform write (instances uploaded once per scene).

## Progress log
- 2026-12-20 FP14.modelcraft.118: ModelCraft Pattern modifier (0.14 MW.300): cc_m3d::mesh_pattern wireframe/perforated/honeycomb/balls with piece join, estimate/mergeFlat/dualOf, and the earcut hole leftmost-node fix, with JS-oracle test.
- 2026-12-20 FP14.modelcraft.119: ModelCraft modifier apply/evaluate (0.7 MD.3): cc_m3d::mesh_modifiers apply_mod for all 17 modifiers, evaluate (flags/upTo/budget/refs/info/notes), mod-eval helpers make_lattice/clean_lattice, gridbin::BoolOps::boolean with ManifoldBool exact ops, JS-oracle test mesh_modifiers_apply.
- 2026-12-20 FP14.modelcraft.120: ModelCraft mesh paint and sculpt (0.14 MW.140, 0.7 MD.7): cc_m3d::mesh_sculpt (Sculptor brushes, Target, splitEdge/detail, collapsePlan/reduce, masks) and cc_m3d::mesh_paint (Painter fill/dab/pick, standIn, colorView) with JS-oracle test mesh_sculpt_paint.
- 2026-12-20 FP14.modelcraft.121: ModelCraft mesh selection (0.7 MD.2): cc_m3d::mesh_select MeshSelection (modes, pick, flush, linked/grow/shrink, loops/rings, byAngle, sharp) with JS-oracle test mesh_select.
- 2026-12-20 FP14.modelcraft.122: ModelCraft mesh picker, paint select and lasso pick: cc_m3d::mesh_pick MeshPicker/ViewCamera, mesh_paint_select brushPick/strokePick/applyPick, lasso_pick, Camera implements ViewCamera, JS-oracle test mesh_pick.
- 2026-12-20 FP14.modelcraft.123: ModelCraft remesh helpers (0.7 MD.8): cc_m3d::mesh_remesh sdfGrid/surfaceNear/projectVerts and voxelRemesh wrapper behind a LevelSet trait, JS-oracle test mesh_remesh.
- 2026-12-20 FP14.modelcraft.124: ModelCraft bake maps (0.14 MW.596 lane 2): cc_m3d::mesh_bake bake_maps/bake_error (normal/AO/color maps, margin, cancel) with JS-oracle test mesh_bake.
- 2026-12-20 FP14.modelcraft.125: ModelCraft mesh curves and Inflate: cc_m3d::mesh_curve (sample/curveMesh/editing) and cc_m3d::mesh_inflate (inflateOutline, curveOutlines, effectiveCurve, inflateCurve), JS-oracle test mesh_curve.
- 2026-12-20 FP14.modelcraft.126: ModelCraft UV tools: cc_m3d::mesh_uv (seams, islands, LSCM/ABF unwrap, projections, pack, stretch, second UV set), JS-oracle test mesh_uv.
- 2026-12-20 FP14.modelcraft.127: ModelCraft shading maths and node tables: cc_m3d::shading_lib and cc_m3d::shading_nodes (28 node types, defaults, clean_stops, image_at, WGSL_LIB), JS-oracle test shading_nodes.
- 2026-12-20 FP14.modelcraft.128: ModelCraft shading graph: cc_m3d::shading_graph (new_graph, clean_node, clean_graph, would_cycle, order), JS-oracle test shading_graph.
- 2026-12-20 FP14.modelcraft.129: ModelCraft shading JS evaluator: cc_m3d::shading_compile (const_value, convert_js, compile_js, node JS evaluators of all 28 types), JS-oracle test shading_compile.
- 2026-12-20 FP14.modelcraft.130: ModelCraft shading images and bake: cc_m3d::shading_images (resample, image_keys) and cc_m3d::shading_bake (plan_bake, bake_material, finish_bake), JS-oracle test shading_bake.
- 2026-12-20 FP14.modelcraft.131: ModelCraft texture sets to material graphs: cc_m3d::shading_texset (role_of, pick_maps, texture_set_graph), JS-oracle test shading_texset.
- 2026-12-20 FP14.modelcraft.132: ModelCraft shading WGSL codegen: cc_m3d::shading_wgsl (graph_functions, compile_wgsl, node wgsl generators), exact-string JS-oracle test shading_wgsl.
- 2026-12-20 FP14.modelcraft.133: ModelCraft decals: cc_m3d::shading_decal (make/clean/at/geometry/graph), JS-oracle test shading_decal.
- 2026-12-20 FP14.modelcraft.134: ModelCraft shared pure utilities: undo_report, scale_factors, lumber_sizes, pinned_sizes, workspaces registry, JS-oracle test shared134.
- 2026-12-20 FP14.modelcraft.135: ModelCraft unit table and unit prefs: cc_m3d::unit_table + unit_prefs (byte-identical shared JS copied from the verified BimCraft port, + unit_name), JS-oracle test unity.
- 2026-12-20 FP14.modelcraft.136: ModelCraft my-objects folders: cc_m3d::myobjects_folders (clean paths/names, folder tree, move/drop/remove plans, search), JS-oracle test myobjects_folders.
- 2026-12-20 FP14.modelcraft.137: ModelCraft render/pt-spec.js: constants, matrices, AP1/ACES colour, sRGB, hex/ap1, acesFilmic, displayPixel, pcg/hash4, alphaFor, u32ToUnit; JS-oracle test pt_spec.
- 2026-12-20 FP14.modelcraft.138: ModelCraft render pt-ggx/pt-sampler/pt-tables: cc_m3d::pt_ggx, pt_sampler, pt_tables; JS-oracle test pt_ggx_sampler_tables.
- 2026-12-20 FP14.modelcraft.139: ModelCraft render/pt-ies.js: cc_m3d::pt_ies (IES LM-63 reader, candela_at, profile_grid, grid_lookup); JS-oracle test pt_ies.
- 2026-12-20 FP14.modelcraft.140: ModelCraft render/pt-sky.js: cc_m3d::pt_sky (Preetham sky, equirectangular maps, CDF tables, sampling/pdf/lookup); JS-oracle test pt_sky.
- 2026-12-20 FP14.modelcraft.141: ModelCraft render/pt-bsdf.js redone: cc_m3d::pt_bsdf (OpenPBR params, eval/sample/emitted with CAT masks); JS-oracle test pt_bsdf.
- 2026-12-20 FP14.modelcraft.142: ModelCraft render/pt-camera.js: cc_m3d::pt_camera (exposure, white balance, level camera, lens aperture, header words, motion, camera ray incl. panoramas); JS-oracle test pt_camera.
- 2026-12-20 FP14.modelcraft.143: ModelCraft render/pt-lighttree.js: cc_m3d::pt_lighttree (light tree build, importance, pick, pdfOf); JS-oracle test pt_lighttree.
- 2026-12-20 FP14.modelcraft.144: ModelCraft pt-adapt.js + exr/cube.js: cc_m3d::pt_adapt (adaptive sampling) and cc_m3d::exr_cube (.cube LUT read/write/apply); JS-oracle test pt_adapt_cube.
- 2026-12-20 FP14.modelcraft.145: ModelCraft render/pt-post.js: cc_m3d::pt_post (clean settings, view transforms aces/agx/filmic/standard, bloom, glare, post with LUT); JS-oracle test pt_post.
- 2026-12-20 FP14.modelcraft.146: ModelCraft render/pt-mix.js: cc_m3d::pt_mix (mix keys, cleanMix, gains, mixedLinear, compose beauty/elements/guides); JS-oracle test pt_mix.
- 2026-12-20 FP14.modelcraft.147: ModelCraft render/pt-volume.js: cc_m3d::pt_volume (fog/grid volumes, delta + ratio tracking, .ccvol, procedural grids); JS-oracle test pt_volume.
- 2026-12-20 FP14.modelcraft.148: ModelCraft render/pt-caustic.js: cc_m3d::pt_caustic (caustic block, readCaustic pick/connect); JS-oracle test pt_caustic.
- 2026-12-20 FP14.modelcraft.149: ModelCraft render/pt-denoise.js: cc_m3d::pt_denoise (TZA weights reader, PU curve, autoexposure, prepare/finish, U-Net conv/pool/upConcat/unet, tilesFor/tileInput/placeTile, denoiseCpu) and cc_m3d::exr_util (half table, halfToFloat, floatToHalf); JS-oracle test pt_denoise.
- 2026-12-20 FP14.modelcraft.150: ModelCraft render/pt-lights.js: cc_m3d::pt_lights (Lights: sky gradient/map, env/portal pdf+sampling, pick/pickProb through the light tree, sample/pdf for SUN/POINT/SPOT/AREA/DISC/TRI/TRI2/ENV with IES, lampHit, emit, factor, groupOf); JS-oracle test pt_lights.
- 2026-12-20 FP14.modelcraft.151: ModelCraft render/pt-output.js: cc_m3d::pt_output (png_bytes/png16 with exact deflateZlib level 6 + crc32, exr_channels/group_channel, zip_stored/unzip_stored, read_render_file with EXR reader callback, crc32/adler32/deflate_zlib); JS-oracle test pt_output. Deferred: exrBytes/writeRenderFile need exr/exr.js writeExr (EXR slice).
- 2026-12-20 FP14.modelcraft.152: ModelCraft compute BVH (compute/bvh-core.js, bvh-wide.js, bvh-scene.js): cc_m3d::bvh_core (f32down/up, triBoxes, buildTree, canonical, refit, packV1, intersectTri, closestHit, anyHit, sahCost), cc_m3d::bvh_wide (toWide, childInfo, decodeChild, refitWide, traverseWide), cc_m3d::bvh_scene (invAffineRows, buildScene, sceneHit, sceneOccluded, moveInstances, refitMesh, headerWords, sceneBuffers/View, packV2, sceneFromV2); JS-oracle test bvh_compute.
- 2026-12-20 FP14.modelcraft.153: ModelCraft render/pt-ref.js: cc_m3d::pt_ref (Tracer: trace/transmit, surface with box/triplanar textures and normal maps, matAt, radiance with NEE+BSDF MIS/RR/sheets/cut-outs/Beer-Lambert/dispersion, elements+groups, media event/transmit/phase, caustic light paths, render, lightTrace, toBytes); JS-oracle test pt_ref.
- 2026-12-20 FP14.modelcraft.154: ModelCraft render/pt-pack.js core: cc_m3d::pt_pack (Param/RecordTex/record_from/finish_record/openpbr_record, emission_of, basis/portals_from, build_lights for every lamp kind/IES/triangle lights/portals/skies/groups, far_plane, invert4, set_camera); JS-oracle test pt_pack.
- 2026-12-20 FP14.modelcraft.155: ModelCraft render/pt-pack.js scene front doors: cc_m3d::pt_pack (bake_triangles, mesh_records, assemble with light parts/instances/cameras/vol parts/caustics/elements, pack_bench, volume_parts); JS-oracle test pt_pack_scene.
- 2026-12-20 FP14.modelcraft.156: ModelCraft earcut circular-hole oracle (tests/earcut.rs): square with a 12-point circular hole — 48 indices, 16 CCW triangles, area 0.97 per JS earcut; guards the .118 hole-leftmost fix.
- 2026-12-21 FP14.modelcraft.157: ModelCraft render/materials.js library: cc_m3d::materials (CATEGORIES, MATERIALS 35, material/is_material_id, document materials/listeners/layers, decals, planarUV/planarUVs); JS-oracle test materials.
- 2026-12-21 FP14.modelcraft.158: ModelCraft render/textures.js procedural textures: cc_m3d::textures (rng, hash2, fbm/fbm2, 12 generators, make_texture with TexInput); JS-oracle test textures.
- 2026-12-21 FP14.modelcraft.159: ModelCraft render/looks.js part 1: cc_m3d::looks (SKIES/NIGHT/LOOKS/DISPERSION tables, colorKey, parseDispersion, lookFor, lampCandela/lampAt, halton/hemisphere/sunDisc, sizeFor, basis/farPlane); JS-oracle test looks.
- 2026-12-21 FP14.modelcraft.160: ModelCraft render/pt-pack.js material front doors: cc_m3d::pt_pack lib_layer + material_record (ground, mat: library/gems/node pbr, img: hex, looks/dispersion, textures); JS-oracle test pt_pack_material.
- 2026-12-21 FP14.modelcraft.161: ModelCraft render/pt-pack.js appLightParts: cc_m3d::pt_pack AppLightParts/app_light_parts (skies, night, sun, physical Preetham, HDRI, IES profiles by lamp name); JS-oracle test pt_pack_lights.
- 2026-12-21 FP14.modelcraft.162: ModelCraft render/pt-pack.js packScene: cc_m3d::pt_pack pack_scene (material keys/layers, ground, two-level instancing, one-level, lights, camera, volumes, assemble + notes); JS-oracle test pt_pack_packscene.
- 2026-12-21 FP14.modelcraft.163: ModelCraft pt-ref media + caustic integration: assemble useOf toggle fix + pt_ref_integration test (pack_scene-built caustic and fog/cloud scenes, radiance, accum, lightTrace, toBytes).
- 2026-12-21 FP14.modelcraft.164: ModelCraft looks.js part 2 (clean_settings, scene presets, view hints), engines.js pure helpers and keep-copy.js cleanKeep; JS-oracle test looks_scenes.
- 2026-12-21 FP14.modelcraft.165: ModelCraft engines.js registry half: cc_m3d::engines cleanEngineOpts/validateEngine/createRegistry/defaultEngine/saveDefaultEngine with JS-oracle test.
- 2026-12-21 FP14.modelcraft.166: ModelCraft keep-copy.js createKeeper scheduler: cc_m3d::keep_copy Keeper with JS-oracle test.
- 2026-12-21 FP14.modelcraft.167: ModelCraft EXR writer + PIZ encoder: cc_m3d::exr_write write_exr/piz_encode with 37-case byte-exact JS-oracle test.
- 2026-12-21 FP14.modelcraft.168: ModelCraft HDR writer (exr/hdr.js isHdr/writeHdr): cc_m3d::exr_hdr with 16-case byte-exact JS-oracle test.
- 2026-12-20 FP14.modelcraft.117: ModelCraft relief modifier maths (0.14 MW.130): cc_m3d::mesh_relief patterns/height/edgeLengths/coarseLimit/levelsFor/ballFace/ballPlan/relief with JS-oracle test.
- 2026-12-21 FP14.detailcraft.131: DetailCraft USDC binary layer writer (writeUsdc); byte-exact 1 oracle test, full cc-detail suite 139 passed/1 ignored.
- 2026-12-21 FP14.detailcraft.130: DetailCraft USDZ packages (readUsdz/writeUsdz/isZip/crc32); 1 oracle test, full cc-detail suite 138 passed/1 ignored.
- 2026-12-21 FP14.detailcraft.129: DetailCraft buildMitre + build.js planes/endCuts (mitre plates, bolts, welds, stiffeners, checks, info; part endCuts); 1 oracle test (13 scenarios), full cc-detail suite 137 passed/1 ignored.
- 2026-12-21 FP14.detailcraft.128: DetailCraft mitre connection model wiring (addConnection, file read, param defaults, typed bEnd, reference to_json formatVersion); 1 oracle test (+ full cc-detail suite 136 passed/1 ignored).
- 2026-12-21 FP14.detailcraft.127: DetailCraft RC model/file wiring (addRc/updateRc/removeRc, mesh types, loose bars, rc phases, version 4 / formatVersion 3, file read); 1 oracle test.
- 2026-12-21 FP14.detailcraft.126: DetailCraft readRebar (IFC IfcReinforcingBar → loose bars: swept disks and mapped items, polylines/indexed polycurves with arc vertices, composite curves with trimmed circles, hosts from aggregates/nests, skip reasons); 1 oracle test.
- 2026-12-20 FP14.detailcraft.125: DetailCraft rcBuild (the RC structure built: element items with bars and checks, loose-bar groups, the schedule over the structure, mesh sheets marked together, settings, byId and labels); 1 oracle test.
- 2026-12-20 FP14.detailcraft.124: DetailCraft RC element checks (checkElement: laps/anchorage/set-out/lap-plan issues, beam/column/slab/wall checks in ACI and EC2, mesh layers and minimum steel) and startersBelow; 1 oracle test (8 elements × ACI/EC2 + starters).
- 2026-12-20 FP14.detailcraft.122: DetailCraft USD geometry reading (transforms, valueAt, meshes, built-in shapes, units/up axis), SDF layer model (type table, paths, layer/field edits, variants) and the USDA text writer; 5 oracle tests.
- 2026-12-20 FP14.detailcraft.121: DetailCraft RC element bars (elementBars/panelBars: beams, columns, slabs, walls with laps, anchors, mesh layers, trims, edge U-bars); 1 oracle test (8 elements).
- 2026-12-20 FP14.detailcraft.123: DetailCraft USD foundation (cc-usd messages/util/lz4/intcode: messages, limits, half floats, byte reader/writer, LZ4, integer coding); 3 oracle tests.
- 2026-12-20 FP14.detailcraft.120: DetailCraft RC element bodies (bodyOf) and rcAnchor markers; 1 oracle test.
- 2026-12-20 FP14.detailcraft.119: DetailCraft cleanRc (rc file settings, elements with ids/phases, loose bars, mesh types, warnings); 1 oracle test.
- 2026-12-20 FP14.detailcraft.118: DetailCraft RC element clean + placing helpers (rc/elements.js part 1: cleanSettings, cleanElement, layout/stations/pieces/frames/aciCover); mesh clean guards accept arrays as JS objects; 1 oracle test.
- 2026-12-20 FP14.detailcraft.117: DetailCraft framing panel shop sheet (panelPage) and panelsPdf; panels now nest their spec as the JS does; 1 oracle test.
- 2026-12-20 FP14.detailcraft.116: DetailCraft erection picks, sequence and crane plan; 1 oracle test (2 fixture states).
- 2026-12-20 FP14.detailcraft.115: DetailCraft framing constants (MATERIALS, TIMBER_DENSITY); 1 test.
- 2026-12-20 FP14.detailcraft.114: DetailCraft erection problems + movie data; 1 test.
- 2026-12-20 FP14.detailcraft.113: DetailCraft RC adapter tail (roleText, looseGroups, checkText, rcProblems); 1 test.
- 2026-12-20 FP14.detailcraft.112: DetailCraft RC adapter helpers (barOf, mergeInto, cleanMeshTypes, rcLabels, mergeSchedule, meshTable); 1 test.
- 2026-12-20 FP14.detailcraft.111: DetailCraft constructability engine (access/bolts/weld/weldaccess/water) over clash solids; 1 test.
- 2026-12-20 FP14.detailcraft.110: DetailCraft mitre discovery (defaults, bEnd, membersOf, find/free/similar mitres); 1 test.
- 2026-12-20 FP14.detailcraft.109: Switch DetailCraft overlaps (clash/drawings/plate_shape/sections) to shared cc_cad_geom::geom2d; existing tests pass.
- 2026-12-20 FP14.detailcraft.108: Shared lencalc (cc-cad) + DetailCraft numtext number boxes; 2 tests.
- 2026-12-20 FP14.detailcraft.107: Shared geom2d/geom-vec helpers consolidated in cc-cad-geom (shared change); 1 test.
- 2026-12-20 FP14.detailcraft.106: DetailCraft My objects object-picture plan bounds/strokes; 1 test.
- 2026-12-20 FP14.detailcraft.105: DetailCraft Studio Live state-diff core (diff/apply/invert/touched/keyOf/strip + canonical); 1 test.
- 2026-12-20 FP14.detailcraft.104: DetailCraft IFC file → IDS source adapter (IfcSourceFile in cc-io-detail); 1 test.
- 2026-12-20 FP14.detailcraft.103: DetailCraft IDS problems + session (problem ids/found hashes/more, summary, session run/view/changed); 1 test.
- 2026-12-20 FP14.detailcraft.102: DetailCraft IDS checker (facetMatch, candidates, checkIds); 1 test.
- 2026-12-20 FP14.detailcraft.101: DetailCraft IDS access model (types/predefined, psets/quantities, units→SI, classifications, materials, partOf, labels); 1 test.
- 2026-12-20 FP14.detailcraft.100: DetailCraft IFC schema tables + IDS reader (readParam/readIds/audit/facetText); 2 tests.
- 2026-12-20 FP14.detailcraft.99: DetailCraft IDS foundations (XML reader, XSD regex engine, values match/paramText/valueText); 3 tests.
- 2026-12-20 FP14.detailcraft.98: DetailCraft unit-prefs (stored prefs, setOn/setStar/reset, choices, defaultUnit, optionText); 1 test.
- 2026-12-20 FP14.detailcraft.97: DetailCraft reference pictures engine (areaclip, ids/record, picture); 3 tests.
- 2026-12-20 FP14.detailcraft.96: DetailCraft steel stair generator (rules, solve, build parts, cut list/CSV, tread detail, BIM element); 1 test.
- 2026-12-20 FP14.detailcraft.95: DetailCraft issuelog history part 2 (changelog table/CSV/Markdown, JSON exchange, merge, fromSheetIssues); 1 test.
- 2026-12-20 FP14.detailcraft.94: DetailCraft issuelog history part 1 (prints, clean, pack, plan/add/remove, changesSince, records); 1 test.
- 2026-12-20 FP14.detailcraft.93: DetailCraft unit-table (69 units, convert/parse/parseTo/format, marks, INSUNITS); 1 test.
- 2026-12-20 FP14.detailcraft.92: DetailCraft frame-design designTables; 1 test.
- 2026-12-20 FP14.detailcraft.91: DetailCraft frame-concrete concreteTables + cleanConcrete defaults fix; 1 test.
- 2026-12-20 FP14.detailcraft.90: DetailCraft plate-draw (geometry/colours/labels, deflected edges, report tables); 1 test.
- 2026-12-20 FP14.detailcraft.89: DetailCraft plate-bim addPlates/floorLoadCases + bim slabsAndWalls; 1 test (app/fem complete).
- 2026-12-20 FP14.detailcraft.88: DetailCraft app/fem frame-dyn responseSpectrum + timeHistory; 1 test.
- 2026-12-20 FP14.detailcraft.87: DetailCraft app/fem pushoverOfFrame + nlTimeHistoryOfFrame; 1 test.
- 2026-12-20 FP14.detailcraft.86: DetailCraft app/fem frame-push core (nlSystem, hinge return mapping, assemble, linSolve/fixControl); 1 test.
- 2026-12-20 FP14.detailcraft.85: DetailCraft app/fem dyn-core (spectrum, combinations, ground-motion I/O, SDOF/modal history, Newmark); 1 test.
- 2026-12-20 FP14.detailcraft.84: DetailCraft app/fem bim fromFrame/frameLoads/resolveAreaLoads + frame-fem modalOfFrame/modeSolution; 1 test.
- 2026-12-20 FP14.detailcraft.83: DetailCraft app/fem mixed model (build, static solve, reactions, modal, shell/solid/beam results); 1 test.
- 2026-12-20 FP14.detailcraft.82: DetailCraft app/fem tet10 (shapes, Stroud stiffness, consistent mass, stress, face pressure); 1 test.
- 2026-12-20 FP14.detailcraft.81: DetailCraft app/fem shell element (axes, MITC4/DKQ bending, incompatible membrane, drilling, mass, resultants, area load); 1 test.
- 2026-12-20 FP14.detailcraft.80: DetailCraft app/fem linalg (Coo/Csr, IC(0) PCG, Jacobi eig, dense solve); 1 test.
- 2026-12-20 FP14.detailcraft.79: DetailCraft app/fem rectBiaxial exact plastic N/My/Mz; 1 test (5 oracle cases).
- 2026-12-20 FP14.detailcraft.78: DetailCraft plate mesher (meshOutline grid/transfinite/split, slabPlates/wallPlates); 2 tests.
- 2026-12-20 FP14.detailcraft.77: DetailCraft frame-solve `combine` wrapper (sets + plate/floors); 1 test.
- 2026-12-19 FP suite integration: the seven 0.14 app branches are merged on `feat/fp-suite-0.14` at `aba0479a` (merge commits `2550774d`, `f030e5cf`, `da532fd6`, `d78f5900`, `21cfc33d`, `a16ad582`); MarkupCraft/TakeoffCraft shared state was separated in `2ac9b164`; the merged UI check passes through MarkupCraft+TakeoffCraft and currently hits rustc's stack limit with all seven apps — see `docs/suite-0.14.md`.
- 2026-12-15 FP14.modelcraft.116: ModelCraft Catmull-Clark subdivision (0.7 MD.4): cc_m3d::subdiv subdivide/flat/creaseOf/limitPositions with JS-oracle test.
- 2026-12-15 FP14.modelcraft.115: ModelCraft mesh ops finish (0.7 MD.2): subdivide, loopCut/ringFrom, bridgeLoops, spin, bisect, knife, gridFill with JS-oracle tests; all ops.js exports ported.
- 2026-12-14 FP14.modelcraft.111: ModelCraft mesh ops start (0.7 MD.2): newVert/vertexNormals/deleteElems/mergeVerts/mergeByDistance/smoothVerts with JS-oracle test.
- 2026-12-14 FP14.modelcraft.110: ModelCraft modifiers stack config + combine (0.7 MD.3) with JS-oracle test; applyMod/evaluate open on ops/subdiv/relief/pattern-skin.
- 2026-12-14 FP14.modelcraft.109: ModelCraft modifiers decimateTris (0.7 MD.3) with JS-oracle test.
- 2026-12-14 FP14.modelcraft.108: ModelCraft modifiers nearestOnTris (0.7 MD.3) with JS-oracle test.
- 2026-12-14 FP14.modelcraft.107: ModelCraft bvh (0.11 PERF): BoxTree/boxesOf with JS-oracle test.
- 2026-12-14 FP14.modelcraft.106: ModelCraft mesh primitives (0.7 MD.2): nine primitives with uv/sharp edges, JS-oracle test.
- 2026-12-14 FP14.modelcraft.105: ModelCraft mesh sets (0.14): named selection sets with JS-oracle test.
- 2026-12-14 FP14.modelcraft.104: ModelCraft Mesh helpers (0.7 MD.1): pathSteps/applySteps/slotCopy/slotHash with JS-oracle test.
- 2026-12-14 FP14.modelcraft.103: ModelCraft Mesh files/append/clone/state + earcut (0.7 MD.1): JS-oracle tests.
- 2026-12-14 FP14.modelcraft.102: ModelCraft Mesh workspace core (0.7 MD.1): mesh_ws half-edge mesh, attributes/flags, add/remove/replace faces, normals/info, delta undo; JS-oracle cube test.
- 2026-12-14 FP14.modelcraft.101: ModelCraft mesh modifier geometry helpers (0.7 MD.3): noise3/latticeDisplace/curveFrames with JS-oracle test.
- 2026-12-14 FP14.modelcraft.100: ModelCraft mesh lasso loop (0.14): thin/makeLoop/inLoop with JS-oracle test; lassoPick open.
- 2026-12-14 FP14.modelcraft.99: ModelCraft loopcut (0.12 DC.118): ringOf/fractionsFor/loopPlan/loopCut/ratioAtRay with cube test.
- 2026-12-14 FP14.modelcraft.98: ModelCraft mesh-reduce (0.14 MW.149): m3d::mesh_reduce quadric edge-collapse reducer with JS-oracle cube test.
- 2026-12-14 FP14.modelcraft.97: ModelCraft cc-nurbs fit tolerance pass (0.8 SU.747b): farBetween/rebuildSmooth/rebuildToTolerance and curveFromPolyline thinning, JS-oracle test.
- 2026-12-14 FP14.modelcraft.96: ModelCraft cc-nurbs fit corners/straightness/curveFromPolyline (0.8 SU.747b) with L/square test; tolerance rebuild pass open.
- 2026-12-14 FP14.modelcraft.95: ModelCraft cc-nurbs construct extend (0.8 SU.747b): de Casteljau extension, length search, edge flip/swap, test.
- 2026-12-14 FP14.modelcraft.94: ModelCraft cc-nurbs construct network (0.8 SU.747b): pchip family refit, ordered curves, Gordon blend, network test.
- 2026-12-14 FP14.modelcraft.93: ModelCraft cc-nurbs surface closestPoint pole handling (0.8 SU.747b) with cone test.
- 2026-12-14 FP14.modelcraft.92: ModelCraft cc-nurbs construct curveCurve (0.8 SU.747b): closest pair of parameters with test.
- 2026-12-14 FP14.modelcraft.91: ModelCraft cc-nurbs construct offset/rebuild (0.8 SU.747b): offset along normals, rebuild resample+fit, test.
- 2026-12-14 FP14.modelcraft.90: ModelCraft cc-nurbs construct polynomial/coons (0.8 SU.747b): polynomial via fitTo, Coons blend of four boundary curves with corner checks; test.
- 2026-12-14 FP14.modelcraft.89: ModelCraft cc-nurbs construct frames/sweep1/sweep2 (0.8 SU.747b): RMF/fixed frames, placeProfile, sweepBy adaptive loft, sweep test.
- 2026-12-14 FP14.modelcraft.88: ModelCraft cc-nurbs construct loft (0.8 SU.747b): skinParams + column interpolation, sections order errors, test.
- 2026-12-14 FP14.modelcraft.87: ModelCraft cc-nurbs fit many/surface fits/fitTo (0.8 SU.747b): interpolateMany/lsqMany/fitSurfaceGrid/fitSurfaceTo/fitTo with test.
- 2026-12-14 FP14.modelcraft.86: ModelCraft cc-nurbs construct core (0.8 SU.747b): compatible/extrude/ruled/revolve/planarPatch with test.
- 2026-12-14 FP14.modelcraft.85: ModelCraft cc-nurbs fit core (0.8 SU.747b): params/averagedKnots/interpolate/fitFixedKnots/approximate/deviation/rebuild with test.
- 2026-12-14 FP14.modelcraft.84: ModelCraft cc-nurbs analysis maps/comb/isoLines/deviation (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.83: ModelCraft cc-nurbs surface closestPoint/tessellate (0.8 SU.747b): sampling+seam wrap+Newton, span-bound grid, analytic normals/KH with test.
- 2026-12-14 FP14.modelcraft.82: ModelCraft cc-nurbs surface operations and edges (0.8 SU.747b): insert/refine/elevate/reverse/swap/split/reparam/transform/area/edges with test.
- 2026-12-14 FP14.modelcraft.81: ModelCraft cc-nurbs surface core (0.8 SU.747b): nurbs_surface clean/point/derivs/normal/forms/curvature/isoCurve with bilinear test.
- 2026-12-14 FP14.modelcraft.80: ModelCraft cc-nurbs join (0.8 SU.747b): C0 chain with degree raise/reparam/weight matching, join test.
- 2026-12-14 FP14.modelcraft.79: ModelCraft cc-nurbs removeKnot A5.8 + knot removal pass after elevate/reduce (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.78: ModelCraft cc-nurbs decompose/elevate/reduce (0.8 SU.747b) with degree test; knot removal after raise/lower open.
- 2026-12-14 FP14.modelcraft.77: ModelCraft cc-nurbs closestParam/arc/circle/polyline/sameCurve (0.8 SU.747b) with test.
- 2026-12-14 FP14.modelcraft.76: ModelCraft cc-nurbs curve operations (0.8 SU.747b): insert/refine/split/segment/reverse/reparam/transform/bbox/arcLength/paramAtLength/tessellate with test.
- 2026-12-14 FP14.modelcraft.75: ModelCraft cc-nurbs curve evaluation (0.8 SU.747b): nurbs_curve data/cleanCurve/point/derivs/tangent/curvature/curvatureVector/torsion/fromH/line with test.
- 2026-12-14 FP14.modelcraft.74: ModelCraft cc-nurbs vec + zebra/ranges (0.8 SU.747b): m3d::nurbs_vec, nurbs_analysis zebra_value/zebra/ranges with test.
- 2026-12-14 FP14.modelcraft.73: ModelCraft NURBS basis (0.8 SU.747b, Priority 2 start): m3d::nurbs_basis findSpan/basisFuns/dersBasisFuns/knots/greville/binomial with test.
- 2026-12-14 FP14.modelcraft.72: ModelCraft print-split bed grid (0.8 SU.929): print_split::grid_for_bed/grid_planes, JS grid assertions test.
- 2026-12-14 FP14.modelcraft.71: ModelCraft model add-ons data + grid bin plate count/bed (0.14 MW.474): Model::addons in file, gb_stage_bed/gb_keep_plates, preview/plan plated offsets; model_addons test and UI check.
- 2026-12-14 FP14.modelcraft.70: ModelCraft swept multi-part group union (0.14 MW.122): wrap::placement_parts_tris, dialog unions parts via ManifoldBool::join; test.
- 2026-12-14 FP14.modelcraft.69: ModelCraft swept solid two-point picks (0.14 MW.122): sweptpts tool, dialog From two points/Pick two points buttons, axis pts; tool test.
- 2026-12-14 FP14.modelcraft.68: ModelCraft Swept solid dialog (0.14 MW.122): mcswept.rs with slide/turn fields, live volume/steps, preview, Make via keep_solid or mesh; UI check.
- 2026-12-14 FP14.modelcraft.67: ModelCraft swept solid keepSolid (0.14 MW.122): cc_m3d::wrap::keep_solid (solidFromTris first, mesh fallback, closed/volume check) with test.
- 2026-12-14 FP14.modelcraft.66: ModelCraft sweep output shell tidy wiring (0.14 MW.122): clean_tris weld/tidy/solidShells/widen used by slide and turn; swept tests pass.
- 2026-12-14 FP14.modelcraft.65: ModelCraft swept shell tidy helpers (0.14 MW.122): solid_shells/widen/tidy in io-m3d swept with a helper test; not yet wired into results.
- 2026-12-14 FP14.modelcraft.64: ModelCraft swept solid turn (0.14 MW.122): turnSolid/turnSteps in io-m3d swept, forward parts, cutNarrow, hulls, binary union, apart nudging; ported JS turn assertions.
- 2026-12-14 FP14.modelcraft.63: ModelCraft swept solid straight slide (0.14 MW.122): io-m3d swept::slide_solid with manifold union/hulls, guards, ported JS slide assertions.
- 2026-12-14 FP14.modelcraft.62: ModelCraft grid bin used plates + placement units (0.14 MW.474): usedPlates count from placement boxes, per-plate layout starts after them; grid bin/frame/vase parts divided by 1000 when placed; UI check.
- 2026-12-14 FP14.modelcraft.61: ModelCraft grid bin preview/plan reflect per-plate offsets (0.14 MW.474): layout applied to cloned built parts for preview and plan; UI check.
- 2026-12-14 FP14.modelcraft.60: ModelCraft grid bin One piece per plate (0.14 MW.474): per_plate checkbox under Split, baseplate pieces centred on bed-sized plates in a row, oversize beside; UI check.
- 2026-12-14 FP14.modelcraft.59: ModelCraft Shapes drag letters and kept shapes (0.14 MW.445): letter tiles, kept-shape drag handle, shapes-drag letter/mine state, drop via Shapes tool; UI check.
- 2026-12-14 FP14.modelcraft.58: ModelCraft Shapes drag from the panel (0.14 MW.445): recipe/starter tiles drag, tool state + Shapes tool, drop places at the pointer, previous tool restored; UI check.
- 2026-12-14 FP14.modelcraft.57: ModelCraft dialog settings and My shapes persistence (0.14): McSet.extras carried in settings.json as modelcraft.extras, restored on dialog/shelf open, saved per frame; serde derive on the dialogs.
- 2026-12-14 FP14.modelcraft.56: ModelCraft vase profile canvas add-point-on-line (0.13 MW.101): click the profile inserts a point between neighbours; UI check.
- 2026-12-14 FP14.modelcraft.55: ModelCraft vase drawn-profile canvas editor (0.13 MW.101): profile polyline with draggable points and double-click removal, synced with the points text; UI check.
- 2026-12-14 FP14.modelcraft.54: ModelCraft pointer-turn dialog previews (grid bin, picture frame, vase): drag yaws/pitches the orthographic preview, shaded depth-sorted triangles; UI check.
- 2026-12-14 FP14.modelcraft.53: ModelCraft grid bin baseplate plan canvas (0.13 MW.102): numbered piece boxes in plan beside the preview; UI check.
- 2026-12-14 FP14.modelcraft.52: ModelCraft dialog preview pictures (grid bin, picture frame, vase): mcpreview draws icon_faces of the built triangles in a 300×150 box; UI check.
- 2026-12-14 FP14.modelcraft.51: ModelCraft Shapes My shapes rename and tool placement (0.14 MW.445): shapes-mine-rename, Tools shapes_mine, ShapesTool pastes kept clip at click; shapes_tool test extended.
- 2026-12-14 FP14.modelcraft.50: ModelCraft Shapes My shapes in the shelf panel (0.14 MW.445): SessionMine store, Keep selection via copy_clip, My shapes tab, Insert via paste_clip centred, delete; UI check.
- 2026-12-14 FP14.modelcraft.49: ModelCraft Shapes shelf icon pictures (0.14 MW.445): recipe and starter tiles draw icon_faces in clickable 52 px boxes, larger letter buttons; UI check.
- 2026-12-14 FP14.modelcraft.48: ModelCraft Vase dialog drawn-profile entry and Pick outline (0.13 MW.101): points text, selected face loop -> outline section, actions; UI check.
- 2026-12-14 FP14.modelcraft.47: ModelCraft Shapes tool letters/starters (0.14 MW.445): ShapesTool places a text3d letter or a starter group on click, Tools shapes_kind/letter/start state fed by the panel; shapes_tool test extended.
- 2026-12-14 FP14.modelcraft.46: ModelCraft Shapes shelf letters and starters (0.14 MW.445): panel tabs, letters/starters list, letter sizes, Insert letter via text3d or starter as a group of parts; UI check.
- 2026-12-14 FP14.modelcraft.45: ModelCraft Shapes tool (0.14 MW.445 shapes-shelf-tool.js ShapesTool): click ground/face places the recipe along the normal, panel pick/sizes, palette/toolbar entry, sh.* catalog strings and click test.
- 2026-12-14 FP14.modelcraft.44: ModelCraft Shapes shelf panel (0.14 MW.445): mcshapes.rs, model.edit=shapes with pick/cancel/insert, groups/search, sizes and Insert in the view middle in one undo step; UI check.
- 2026-12-14 FP14.modelcraft.43: ModelCraft wood joint side picture (0.13 MW.106): host/tongue rectangles, tenon and pocket drawn along the seat frame in the dialog; UI check.
- 2026-12-14 FP14.modelcraft.42: ModelCraft vase remaining assertions (0.13 MW.101): twist mouth ring, star mouth/thinnest, ribs/rings/diamond, star/plain lids; tests extended and passing.
- 2026-12-14 FP14.modelcraft.41: ModelCraft Wood joint dialog (0.13 MW.106 wood-joint-dialog.js): mcwoodjoint.rs, model.edit=woodjoint/wood-joint with swap/cancel/make, pair check, start figures, fields, stats/refusals, replacement of both boards in one undo step; UI check.
- 2026-12-14 FP14.modelcraft.40: ModelCraft wood joint jointSolids (0.13 MW.106): io_m3d::woodjoint_solid with tenon/housing/rebate, shoulders/gap/through, probe, split, stats; JS jointSolids assertions ported and passing.
- 2026-12-14 FP14.modelcraft.39: ModelCraft wood joint findSeat (0.13 MW.106): cc_m3d::woodjoint flat sides/candidates/frames/refusals, SeatOps overlap via ManifoldBool; JS findSeat assertions ported and passing.
- 2026-12-14 FP14.modelcraft.38: ModelCraft Vase and pot dialog (0.13 MW.101 vase-dialog.js): mcvase.rs, model.edit=vase/cancel/make, body/section/top/twist/pattern/wall/holes/foot/saucer/lid fields, size and warning lines, placement with saucer lift and lid beside; UI check.
- 2026-12-14 FP14.modelcraft.37: ModelCraft vase hole-cut CSG test (0.13 MW.101): vase_solid holes with ManifoldBool; three holes, layouts, old forms, plan-only and refusals ported and passing.
- 2026-12-14 FP14.modelcraft.36: ModelCraft vase saucer and lid (0.13 MW.101): saucer_solid and lid_solid with gap/wall/floor/rim, lip/cap/knob and refusals; tests extended.
- 2026-12-14 FP14.modelcraft.35: ModelCraft vaseSolid mesh base (0.13 MW.101): vase_solid with outer/inner rings, foot, patterns/twist, thinnest wall, overhang, hole plan + BoolOps cut, stats/rings; base mesh JS cases and refusals ported and passing.
- 2026-12-14 FP14.modelcraft.34: ModelCraft vase drain-hole planning (0.13 MW.101): normalize_holes + plan_holes (middle/ring/start/circle, edge/middle/neighbour left-outs, 25 limit); tests extended.
- 2026-12-14 FP14.modelcraft.33: ModelCraft vase body and sections (0.13 MW.101 vase-solid.js base): cc_m3d::vase body_profile/controls/monotone, section round/polygon/star/wave/outline, offset_ring, max_rows; JS body/section tests ported and passing.
- 2026-12-14 FP14.modelcraft.32: ModelCraft Picture frame dialog (0.14 MW.463 picture-frame-dialog.js): mcpframe.rs with picture-frame/pframe actions, fields, size/warning lines, refusals, placement of the frame or four split pieces in one undo step; UI check.
- 2026-12-14 FP14.modelcraft.31: ModelCraft Grid bin and baseplate dialog (0.13 MW.102 grid-bin-dialog.js): mcgridbin.rs, model.edit=gridbin/cancel/make, kinds/fields/Fit, size and pieces lines, placement in one undo step; UI check.
- 2026-12-14 FP14.modelcraft.30: ModelCraft picture frame splitFrame (0.14 MW.463): split_frame/clip_half/ray_hit/cuts, four pieces with pegs and sockets, gap 15; JS split test ported and passing.
- 2026-12-14 FP14.modelcraft.29: ModelCraft picture frame tabs and keyhole hang (0.14 MW.463): frame_solid_ops + BoolOps, FrameSpots, prism/cylinder cutters, tab_spots; CSG test ported and passing.
- 2026-12-14 FP14.modelcraft.28: ModelCraft picture frame base (0.14 MW.463 picture-frame-solid.js): profiles, section (rabbet/edges/overhang), outlines, frame_solid + stats, paper sizes; base JS test ported and passing.
- 2026-12-14 FP14.modelcraft.27: ModelCraft grid bin/baseplate solids (0.13 MW.102): bin_solid/baseplate_solids with BoolOps, io_m3d::gridbin_bool ManifoldBool, stats/refusals, CSG half of the JS test ported and passing.
- 2026-12-14 FP14.modelcraft.26: ModelCraft grid bin/baseplate cutters and split (0.13 MW.102): split_cells, margin_of, prism_yz, hole_skin, plate_hole, dove, cell_cut in cc_m3d::gridbin; tests extended.
- 2026-12-14 FP14.modelcraft.25: ModelCraft grid bin/baseplate layout (0.13 MW.102 grid-bin-solid.js pure half) in cc_m3d::gridbin: GRID/cleanFit/rings/levels/clearances/loft/volume/extent; table/fit/ring test ported and passing.
- 2026-12-14 FP14.modelcraft.24: ModelCraft Shapes shelf extras (0.14 MW.445 shapes-shelf-extra.js lane 3): letters/digits, five starters (parts + one solid), hull2, My shapes storage; lane-3 test ported and passing.
- 2026-12-14 FP14.modelcraft.23: ModelCraft Shapes shelf placing (0.14 MW.445 shapes-shelf-place.js lane 2): shape_mesh, place_matrix, icon_faces, typed_sizes; lane-2 test ported and passing.
- 2026-12-14 FP14.modelcraft.22: ModelCraft Shapes shelf recipes (0.14 MW.445 shapes-shelf.js lane 1) in cc_m3d::shapeshelf: 42 recipes with sizes/limits/clamp/makeShape/solidCheck; shapes-shelf-test lane 1 ported and passing.
- 2026-12-14 FP14.modelcraft.21: ModelCraft toolbar entries for Set face angle and Freehand (Modify group), beyond the palette rows.
- 2026-12-14 FP14.modelcraft.20: ModelCraft Set face angle tool (0.14 MW.505 face-angle-tool.js) in cc_m3d_tools: pick face/hinge, pointer turn preview, typed angle/pitch/change (ToolImpl::raw_value hook), undo, refusal messages, palette row + tool test.
- 2026-12-14 FP14.modelcraft.19: ModelCraft set face angle geometry (0.14 MW.505 face-angle.js) in cc_m3d::faceangle: parseAngle, angleFromLevel, hingeOffer, faceAnglePlan/setFaceAngle with corner planes and all refusals; face-angle-test.mjs ported and passing.
- 2026-12-14 FP14.modelcraft.18: ModelCraft Cut list panel (0.14 MW.247 cut-list-panel.js): mccutlist.rs with model.edit=cut-list/cutl-* actions, scope, settings, tables/notes, pick, Copy TSV, Save CSV, Place 3D text; module test.
- 2026-12-14 FP14.modelcraft.17: ModelCraft cut list and lumber sizes (0.14 MW.247 cut-list.js/lumber-sizes.js) in cc_m3d::cutlist: readParts/groupParts/cutReport/cutCsv, 17 lumber sizes; cut-list-test.mjs ported and passing.
- 2026-12-14 FP14.modelcraft.16: ModelCraft IFC export status line (0.14 export-ui.js bc.export/bc.count.*): class counts of the written elements and generic elements after an IFC export (mcact::ifc_export_message + UI test).
- 2026-12-14 FP14.modelcraft.15: ModelCraft variables completion (value-box Tab + clickable popup, word after unit skipped) and Variables panel Last used column (vars_last from value box and length fields).
- 2026-12-14 FP14.modelcraft.14: ModelCraft Freehand options panel (Smoothing/Pull up/Snap in Tools::freehand, shown while the tool is on) and Pull up after drawing hand-off to Push/Pull (PushTool::begin_face via queued microtask); test updated.
- 2026-12-14 FP14.modelcraft.13: ModelCraft Soften preview painting (0.14 soften-panel.js view.softShadow): model3d::scene_of_with overrides the definitions with shadow_defs while the panel is open, rebuilt on model/deg/smooth/coplanar changes.
- 2026-12-14 FP14.modelcraft.12: ModelCraft variables and lencalc (0.14 MW.274): cc_m3d::lencalc + variables, Model variables key saved/loaded/cleaned/undo, units parseLength/parseValue arithmetic & names (+ km/um/yd/mi/mil), value box & length fields use names, mcvars panel (variables/vars-* actions, Copy/Paste CSV); test-variables.mjs ported.
- 2026-12-14 FP14.modelcraft.11: ModelCraft Freehand tool (0.14 MW.347 freehand-tool.js) in cc_m3d_tools: press/drag on ground/axes/face, plane from first point, fitStroke line/circle/curve, add edge/polygon+circle/spline, face selection, JS messages; palette row; test freehand_stroke_draws.
- 2026-12-14 FP14.modelcraft.10: ModelCraft Soften edges plan/preview/write (0.14 MW.237 soften-weld.js) in cc_m3d::soften (targets/prep/plan/shadowDefs/writeSoften) with JS panel tests; mcsoften.rs panel (soften-edges/softp-apply/softp-cancel, slider/count/checks) and Entity info Slider link.
- 2026-12-14 FP14.modelcraft.9: ModelCraft Model report panel (0.14 model-report-panel.js): mcmodelreport.rs with model-report/report-* actions, scope all/selection, grouping, hidden, table, click-to-select, Copy TSV, Save as CSV (BOM), notes; module tests.
- 2026-12-14 FP14.modelcraft.8: ModelCraft Wrap dialog and placement (0.13 MW.105 wrap-dialog.js, print-solid.js solidFromTris): cc_m3d::wrap collect_points/placement_tris/place_wrapped (face-group solid, keep or replace originals, dead edges), mcwrap dialog with hull/box/margin/keep preview; tests ported.
- 2026-12-14 FP14.modelcraft.7: ModelCraft Entity info Building class and Status pickers (0.14 building-class-ui.js classPicker: mixed/plain/none states, bc.* words, one undo step per choice); explode-curve action name matches JS, weld-edges alias.
- 2026-12-14 FP14.modelcraft.6: ModelCraft model.edit=weld and model.edit=explode (0.14 soften-panel.js weld/explode actions on the selected edges, undo step, selection update, JS status words) with a UI test.
- 2026-12-14 FP14.modelcraft.5: ModelCraft Weld edges and Explode curve (0.14 MW.237 soften-weld.js weldEdges/explodeCurves) in cc_m3d::weld with ported checks; Soften panel plan/preview/write open.
- 2026-12-14 FP14.modelcraft.4: ModelCraft freehand stroke fitting (0.14 MW.347 freehand.js) in cc_m3d::freehand (fitStroke/smoothingTol/planeBasis/fitCircle/curvePolyline/strokeError/interiorPoint/cleanSettings); JS test ported; Freehand tool open.
- 2026-12-14 FP14.modelcraft.3: ModelCraft convex hull (0.13 MW.105 convex-hull.js) in cc_m3d::hull (hullTris/boxTris, weld, coplanar merge, stats, refusals); test ported from convex-hull.mjs; Wrap dialog/placement open.
- 2026-12-14 FP14.modelcraft.2: ModelCraft 0.14.0 help (110 English topics compiled in, 61 new / 49 updated) and the 0.14.0 en + es-MX catalogs merged into assets/lang/modelcraft (6,979 en / 5,814 es-MX keys added; 0.5 keys kept).
- 2026-12-14 FP14.modelcraft.1: ModelCraft building class/status on placements (saved, cleaned, copied), IFC4 classed elements with Status property sets and BaseQuantities, folder flattening; Model report by tag/material/component with CSV (cc_m3d::report + bclass); commands model.edit=class/report and model.report; mrep/bc lang keys en + es-MX; 4 ported tests.

- 2026-12-17 FP14.markupcraft.211: MarkupCraft class edits routed on arrival; lib check clean.
- 2026-12-17 FP14.markupcraft.210: MarkupCraft routes live class ops through inbound_wire; lib check clean.
- 2026-12-17 FP14.markupcraft.209: MarkupCraft class inbound ops; lib check clean.
- 2026-12-17 FP14.markupcraft.208: MarkupCraft puts sealed class steps in the model stream; lib check clean.
- 2026-12-17 FP14.markupcraft.207: MarkupCraft sealed class steps; lib check clean.
- 2026-12-17 FP14.markupcraft.206: MarkupCraft class 1 s tick gate; lib check clean.
- 2026-12-17 FP14.markupcraft.205: MarkupCraft class tick helper; lib check clean.
- 2026-12-17 FP14.markupcraft.204: MarkupCraft class sealed JSON and wire helpers; lib check clean.
- 2026-12-17 FP14.markupcraft.203: MarkupCraft Back restores the teacher own file; lib check clean.
- 2026-12-17 FP14.markupcraft.202: MarkupCraft class Look-in applies the student copy; lib check clean.
- 2026-12-17 FP14.markupcraft.201: MarkupCraft class Look-in checks the student copy; lib check clean.
- 2026-12-17 FP14.markupcraft.200: MarkupCraft presence body with view fields; lib check clean.
- 2026-12-17 FP14.markupcraft.199: MarkupCraft presence carries the class fields; lib check clean.
- 2026-12-17 FP14.markupcraft.198: MarkupCraft generates class-room keys and presence; lib check clean.
- 2026-12-17 FP14.markupcraft.197: MarkupCraft class-room panel thumbnails; lib check clean.
- 2026-12-17 FP14.markupcraft.196: MarkupCraft class controller test; 8 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.195: MarkupCraft's class-room controller state; lib check clean.
- 2026-12-17 FP14.markupcraft.194: MarkupCraft adopts private notes from the host; lib check clean.
- 2026-12-17 FP14.markupcraft.193: MarkupCraft files private notes with the host; lib check clean.
- 2026-12-17 FP14.markupcraft.192: MarkupCraft seals private notes from the Notes panel; lib check clean.
- 2026-12-17 FP14.markupcraft.191: MarkupCraft class-room panel model test; 7 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.190: MarkupCraft's private-notes passphrase UI; lib check clean.
- 2026-12-17 FP14.markupcraft.189: MarkupCraft's split-view state command; lib check clean.
- 2026-12-17 FP14.markupcraft.188: MarkupCraft's class-room payload builders; lib check clean.
- 2026-12-17 FP14.markupcraft.187: MarkupCraft's class-room panel called from the live session; lib check clean.
- 2026-12-17 FP14.markupcraft.186: MarkupCraft's class-room panel widget; lib check clean.
- 2026-12-17 FP14.markupcraft.185: MarkupCraft's class-room panel view model; lib check clean.
- 2026-12-17 FP14.markupcraft.184: MarkupCraft follow tracker test; 1 test passes.
- 2026-12-17 FP14.markupcraft.183: MarkupCraft issues history rides the PDF shell; lib check clean.
- 2026-12-17 FP14.markupcraft.182: MarkupCraft's class-room upkeep tick; lib check clean.
- 2026-12-17 FP14.markupcraft.181: MarkupCraft's class-room presence/snapshot cadence; lib check clean.
- 2026-12-17 FP14.markupcraft.180: MarkupCraft's class-room snapshot inflate; lib check clean.
- 2026-12-17 FP14.markupcraft.179: MarkupCraft's class-room sealed edits; lib check clean.
- 2026-12-17 FP14.markupcraft.178: MarkupCraft's class-room route decisions; lib check clean.
- 2026-12-17 FP14.markupcraft.177: MarkupCraft's class-room foreign routing; lib check clean.
- 2026-12-17 FP14.markupcraft.176: MarkupCraft's class-room ingest; lib check clean.
- 2026-12-17 FP14.markupcraft.175: MarkupCraft's class-room wrapper helpers; lib check clean.
- 2026-12-17 FP14.markupcraft.174: MarkupCraft's class-room room-key helpers; lib check clean.
- 2026-12-17 FP14.markupcraft.173: MarkupCraft's follow chip; lib check clean.
- 2026-12-17 FP14.markupcraft.172: MarkupCraft's class-room roster helpers; 6 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.171: MarkupCraft's live follow/stop buttons; lib check clean.
- 2026-12-17 FP14.markupcraft.170: MarkupCraft's follow view and tracker tick; lib check clean.
- 2026-12-17 FP14.markupcraft.169: MarkupCraft's follow tracker engine; lib check clean.
- 2026-12-17 FP14.markupcraft.168: MarkupCraft preserves MarkupCraftShell on save; lib check clean.
- 2026-12-17 FP14.markupcraft.167: MarkupCraft's MarkupCraftShell PDF persistence; test passes.
- 2026-12-17 FP14.markupcraft.166: MarkupCraft onUnitsChange keeps the calibration unit valid; lib check clean.
- 2026-12-17 FP14.markupcraft.165: MarkupCraft's live people presence line; lib check clean.
- 2026-12-17 FP14.markupcraft.164: MarkupCraft's content-clip clean and paste helpers; test passes.
- 2026-12-17 FP14.markupcraft.163: MarkupCraft's adopt-from-host notes; 9 notes tests pass.
- 2026-12-17 FP14.markupcraft.162: MarkupCraft's OCR offline extra files; 3 OCR tests pass.
- 2026-12-17 FP14.markupcraft.161: MarkupCraft's OCR language memory; 2 OCR tests pass.
- 2026-12-17 FP14.markupcraft.160: MarkupCraft's shell lesson probes; test passes.
- 2026-12-17 FP14.markupcraft.159: MarkupCraft's camera marks piping; lib check clean.
- 2026-12-17 FP14.markupcraft.158: MarkupCraft's camera glyph drawing; lib check clean.
- 2026-12-17 FP14.markupcraft.157: MarkupCraft's camera glyph geometry; 14 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.156: MarkupCraft's live presence overlay; lib check clean.
- 2026-12-17 FP14.markupcraft.155: MarkupCraft's settings Select drag shape; lib check clean.
- 2026-12-17 FP14.markupcraft.154: MarkupCraft applies page contrast to the rendered sheet; lib check clean.
- 2026-12-17 FP14.markupcraft.153: MarkupCraft's people-list who/follow words; 13 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.152: MarkupCraft obeys the paste-at setting for Ctrl+V; lib check clean.
- 2026-12-17 FP14.markupcraft.151: MarkupCraft's form appearance refresh flag; 2 form tests pass.
- 2026-12-17 FP14.markupcraft.150: MarkupCraft's notes host store packing; 8 notes tests pass.
- 2026-12-17 FP14.markupcraft.149: MarkupCraft's Forms panel editing; lib check clean.
- 2026-12-17 FP14.markupcraft.148: MarkupCraft's clean-pen command; lib check clean.
- 2026-12-17 FP14.markupcraft.147: MarkupCraft's PDF outline/page-link writer; test passes.
- 2026-12-17 FP14.markupcraft.146: MarkupCraft's presence overlay drawing; lib check clean.
- 2026-12-17 FP14.markupcraft.145: MarkupCraft's presence overlay geometry; 12 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.144: MarkupCraft's clean-pen model loop; 2 pen_clean tests pass.
- 2026-12-17 FP14.markupcraft.143: MarkupCraft's addon job progress/error rules; test passes.
- 2026-12-17 FP14.markupcraft.142: MarkupCraft's form fill command; lib check clean.
- 2026-12-17 FP14.markupcraft.141: MarkupCraft's form value writer; 2 form tests pass.
- 2026-12-17 FP14.markupcraft.140: MarkupCraft's Forms panel; lib check clean.
- 2026-12-17 FP14.markupcraft.139: MarkupCraft's PDF AcroForm reader; test passes.
- 2026-12-17 FP14.markupcraft.138: MarkupCraft's threeFollow camera snap/apply; 11 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.137: MarkupCraft's applySketch model loop; 2 sketch tests pass.
- 2026-12-17 FP14.markupcraft.136: MarkupCraft's Pages dialog with size labels; lib check clean.
- 2026-12-17 FP14.markupcraft.135: MarkupCraft applies Settings mark color/line weight to new styles; lib check clean.
- 2026-12-17 FP14.markupcraft.134: MarkupCraft's Settings dialog + prefs persistence; lib check clean.
- 2026-12-17 FP14.markupcraft.133: MarkupCraft's Notes panel; lib check clean.
- 2026-12-17 FP14.markupcraft.132: MarkupCraft's autosave document state; 21 autosave tests pass.
- 2026-12-17 FP14.markupcraft.131: MarkupCraft's writeJournal driver; 20 autosave tests pass.
- 2026-12-17 FP14.markupcraft.130: MarkupCraft's autosave journal record bookkeeping; 19 autosave tests pass.
- 2026-12-17 FP14.markupcraft.129: MarkupCraft's author name cleaner; 2 markupsettings tests pass.
- 2026-12-17 FP14.markupcraft.128: MarkupCraft's sealed note adoption with remainders; 7 notes tests pass.
- 2026-12-17 FP14.markupcraft.127: MarkupCraft's settings clean/default model; test passes.
- 2026-12-17 FP14.markupcraft.126: MarkupCraft's project bundle open path; lib check clean.
- 2026-12-17 FP14.markupcraft.125: MarkupCraft's people-list row line; 10 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.124: MarkupCraft's folder autosave storage driver; 18 autosave tests pass.
- 2026-12-17 FP14.markupcraft.123: MarkupCraft's KvStore autosave adapter; 17 autosave tests pass.
- 2026-12-17 FP14.markupcraft.122: MarkupCraft's autosave Store adapter trait; 16 autosave tests pass.
- 2026-12-17 FP14.markupcraft.121: MarkupCraft's follow journal wrapper; 5 journal tests pass.
- 2026-12-17 FP14.markupcraft.120: MarkupCraft's autosave doc rename/close; 15 autosave tests pass.
- 2026-12-17 FP14.markupcraft.119: MarkupCraft's journal base-or-delta choice; 14 autosave tests pass.
- 2026-12-17 FP14.markupcraft.118: MarkupCraft's autosave engine + PDF hooks; 13 tests pass.
- 2026-12-17 FP14.markupcraft.117: MarkupCraft's journal documents/hooks; 4 journal tests pass.
- 2026-12-17 FP14.markupcraft.116: MarkupCraft's history view/revive hooks; 3 history tests pass.
- 2026-12-17 FP14.markupcraft.115: MarkupCraft's chunks view/revive hooks; 3 chunks tests pass.
- 2026-12-17 FP14.markupcraft.114: MarkupCraft's presence overlay easing state; 9 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.113: MarkupCraft's presence overlay rows; 8 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.112: MarkupCraft's classroom msgpack length measurement; 5 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.111: MarkupCraft's clean-copy note stripping; 6 notes tests pass.
- 2026-12-17 FP14.markupcraft.110: MarkupCraft's workspace tables; test passes.
- 2026-12-17 FP14.markupcraft.109: MarkupCraft's people-list row data; 7 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.108: MarkupCraft's people-list ordering; 6 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.107: MarkupCraft's notes visibility value; 5 notes tests pass.
- 2026-12-17 FP14.markupcraft.106: MarkupCraft's camera switch storage value; 5 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.105: MarkupCraft's three.js camera view helpers; 4 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.104: MarkupCraft's live camera marker helper; 3 live_presence tests pass.
- 2026-12-17 FP14.markupcraft.103: MarkupCraft's tool shortcut map (`toolkeys.rs`); test passes.
- 2026-12-17 FP14.markupcraft.102: MarkupCraft's scope select values; 4 notes tests pass.
- 2026-12-17 FP14.markupcraft.101: MarkupCraft's `dl_rows` helper; lib check clean (test unrun: rustc LLVM crash).
- 2026-12-17 FP14.markupcraft.100: MarkupCraft's `pack_for` sealed-list helper; 3 notes tests pass.
- 2026-12-17 FP14.markupcraft.99: MarkupCraft's notes list/adopt helpers; 2 notes tests pass.
- 2026-12-17 FP14.markupcraft.98: MarkupCraft's notes pack/adopt engine (`pack_notes`/`adopt_blob`); test passes.
- 2026-12-17 FP14.markupcraft.97: MarkupCraft's note/private scope on Markup (`scope`, is_note/is_private/is_shared); test passes.
- 2026-12-17 FP14.markupcraft.96: MarkupCraft's classroom X25519/HKDF/XChaCha helpers; 4 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.95: MarkupCraft's classroom marker bytes (`marker_bytes`/`is_marker`); 3 live_classroom tests pass.
- 2026-12-17 FP14.markupcraft.94: MarkupCraft's `assertion_audience` helper; 3 live_crypto tests pass.
- 2026-12-17 FP14.markupcraft.93: MarkupCraft's `uid_from` join/clock helper; test passes.
- 2026-12-17 FP14.markupcraft.92: MarkupCraft's split-view state machine (`Split`, activate/save); 2 tests pass.
- 2026-12-17 FP14.markupcraft.91: MarkupCraft's signed-in assertion verification (`verify_assertion`); 2 tests pass.
- 2026-12-17 FP14.markupcraft.90: MarkupCraft's split-view pane seeds (`viewports.rs`, `seed`/`reseed`); test passes.
- 2026-12-17 FP14.markupcraft.89: MarkupCraft's live crypto code/link helpers (`live_crypto.rs`); test passes.
- 2026-12-17 FP14.markupcraft.88: MarkupCraft's classroom `ClassStore` (rooms/ops/snapshots/thumbs); 2 tests pass.
- 2026-12-17 FP14.markupcraft.87: MarkupCraft's private-notes keychain (`Keychain` state machine, storage/RNG traits); 3 tests pass.
- 2026-12-17 FP14.markupcraft.86: MarkupCraft's private-notes PBKDF2/AES-GCM sealing (`derive_key`/`seal_with_iv`/`open_blob`, browser vector test); 2 tests pass.
- 2026-12-17 FP14.markupcraft.85: MarkupCraft's private-notes blob helpers (`private_notes.rs`); test passes.
- 2026-12-17 FP14.markupcraft.84: MarkupCraft's classroom wire/ago helpers (`live_classroom.rs`); test passes.
- 2026-12-17 FP14.markupcraft.83: MarkupCraft's live presence/follow pure helpers (`live_presence.rs`, `live_follow.rs`); 2 tests pass.
- 2026-12-17 FP14.markupcraft.82: MarkupCraft's `uiutil::download_name` (download.js file-name rule); test passes.
- 2026-12-17 FP14.markupcraft.81: MarkupCraft's reply author prompt (`field_reply_offering_author`, `pending_reply`); lib check clean.
- 2026-12-17 FP14.markupcraft.80: MarkupCraft's `uiutil::short_date`/`date_time` (ui-util.js date words); test passes.
- 2026-12-17 FP14.markupcraft.79: MarkupCraft's Settings › General › Units dialog (`markupunits.rs`, `UnitPrefs` prefs, `markup.units`); lib check clean.
- 2026-12-17 FP14.markupcraft.78: MarkupCraft's record author prompt (`FDialog::AuthorPrompt`, `field_new_offering_author`, `pending_author`); lib check clean.
- 2026-12-17 FP14.markupcraft.76: MarkupCraft's My objects panel and client — `markupmyobj.rs` state/panel/transport and `markup.myobjects` commands.
- 2026-12-17 FP14.markupcraft.72–.74: MarkupCraft batch links, Arc tool and Issues UI — `markupbatch.rs`, `markuparc.rs` (plus `tkarc` for Takeoff), `markupissues.rs`, commands and panel glue.
- 2026-12-17 FP14.markupcraft.64: MarkupCraft's tasks tab and task commands — `markuptasks.rs`, Tasks tab, Check now, task dialog/sidecar/CSV, `tasks_*` commands.
- 2026-12-17 FP14.markupcraft.77: MarkupCraft record remove confirmation and attachment file picker.
- 2026-12-17 FP14.markupcraft.70: MarkupCraft's document PDF (`report/doc-pdf.js`, `report/outline.js` pure plan) — `doc_pdf.rs` (text_width, font_kinds, FONT_FILES, layout, handwritten PDF 1.4 assembly, doc_pdf_fonts), `report_outline.rs` (write_outline_plan, add_page_link); 5 node-oracle tests; open: pdf-lib outline/page-link object graph and app wiring.
- 2026-12-17 FP14.markupcraft.69: MarkupCraft's TrueType PDF font embedding (`report/pdf-font.js`) — `pdf_font.rs` (read_ttf, FontUse, missing_glyphs, subset_ttf, font_objects); 6 tests with byte-exact node-oracle subsets/font objects; open: Thai font fixture, async pack.
- 2026-12-17 FP14.markupcraft.71: MarkupCraft summary page sizes (0.10 SU.1805) — `SummaryPage`/`summary_sheets_with_pages` (By-sheet Paper size column, Page sizes worksheet), `SheetRef.size/size_mm`, `summary_pdf_with_pages` page-sizes line, UI builds page rows for every open sheet with the odd-size grouping; 3 tests; lib check clean.
- 2026-12-17 FP14.markupcraft.68: MarkupCraft's field record BCF export — `bcf.rs` `RecordTopic`/`build_record_bcf` (RFI/Submittal/Daily-log topics, comments, viewpoint, snapshot), extensions.xsd record types/statuses, `field_export_bcf` + `markup.record export:bcf`; 1 test pinned by the JS formulas, UI check pending on the host.
- 2026-12-17 FP14.markupcraft.67: MarkupCraft's My objects client model (`myobjects/my-objects.js`, `keep-store.js` DOM-free parts) — `myobj_client.rs` (uuid/token/read_token, clean_card/clean_list, query/request builders, list_all_more, size_text, kept_record, keep_error_code, 76 EN keys); 7 tests pinned to the JS module under node.
- 2026-12-17 FP14.markupcraft.66: MarkupCraft's lasso selection core (`lasso-core.js`) — `lasso_core.rs` (LASSO_MODES/next_mode/lasso_mode, thin, point_in_poly, segs_cross, lasso_select with the grid index and runs_inside); 5 tests pinned to the JS module under node.
- 2026-12-17 FP14.markupcraft.65: MarkupCraft's area clip helpers (`areaclip.js`) — `areaclip.rs` (constants, png_size, make_area_clip, clean_area_clip, same_image, size_mm, ellipse_points, shape_box, overlay_pixels, pixels_for, fit_two_points, turned_size); 9 tests pinned to the JS module under node.
- 2026-12-17 FP14.markupcraft.75: MarkupCraft remaining help topics — the 23 missing English help files (0.12.1 + 0.14.0) added under studio/ui-egui/help/markupcraft and registered in help_files.rs (61 topics); lib check clean.
- 2026-12-15 FP14.markupcraft.63: MarkupCraft's mouse input profile (input-mouse.js, 0.5 part 4) — `input_mouse.rs` (InputMouse: mouse/set_mouse/on_mouse/off_mouse, wheel_factor, pan_button, drag_select, action_3d); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.62: MarkupCraft's trackpad wheel pad (wheel-pad.js, 0.7 D7.56) — `wheel_pad.rs` (PadDetector is_swipe/until); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.61: MarkupCraft's PDF font faces (M.14, font-faces.js) — `font_faces.rs` (FACES/clean_face/base_font/font_key/da_name/CSS_FAMILY, the four Times width tables, byte_advance); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.60: MarkupCraft's issue panel host (M.8, issuelog/host.js + the model half of issues-markup.js) — `issuelog_host.rs` (sheet_id, FileHost get/set/changes/issue with the app's own issues merged, markup_sheets, mark_records); 1 test pinned against the JS modules under node; full cc-markup suite green (57 test files).
- 2026-12-15 FP14.markupcraft.59: MarkupCraft's one issue history (M.8, issuelog/history.js) — `issuelog.rs` (next_rev, sheet_print/element_print, clean_history/clean_record, plan_issue/add/remove, changes_since, pack/unpack/compare prints, records, changelog table/csv/markdown, history_json/read_history_json, merge_history, from_sheet_issues); 1 test pinned against the JS module run under node; full cc-markup suite green (58 test binaries).
- 2026-12-15 FP14.markupcraft.58: MarkupCraft's right-to-left text (M.14, report/bidi.js) — `bidi.rs` (shape_arabic with the forms table, first_strong/bidi_levels/visual_line via the unicode-bidi crate, reorder_by_level, bidi_line); unicode-bidi added to cc-markup (Cargo.lock); 1 test pinned against the JS module run under node; full cc-markup suite green (57 test binaries).
- 2026-12-15 FP14.markupcraft.57: MarkupCraft's Library credits (M.14, report/credits.js) — `credits.rs` (step_string, from_ifc_text, dxf_string, from_dxf_text, from_file, merge, line, split, gather, wrap_text, credit_rows, credits_table); 1 test pinned against the JS module run under node; full cc-markup suite green (56 test binaries).
- 2026-12-15 FP14.markupcraft.56: MarkupCraft's FreeText look (M.14, freetext.js) — `freetext.rs` (comps_hex, face_of_name, parse_da/parse_css/parse_rc, ap_text_look over the content stream, free_text_look); 1 test pinned against the JS module run under node; full cc-markup suite green (55 test binaries).
- 2026-12-15 FP14.markupcraft.55: MarkupCraft's table sign-off (M.14, tables/signoff.js) — `tables_signoff.rs` (fingerprint, make_signoff, clean_signoff, holds); 1 test pinned against the JS module run under node; full cc-markup suite green (54 test binaries).
- 2026-12-15 FP14.markupcraft.54: MarkupCraft's My objects folders (M.11, myobjects/folders.js) — `myobj_folders.rs` (clean_path/clean_name, folder_paths, build_tree, objects_in, the move/drop/remove plans, search, still_empty); 1 test pinned against the JS module run under node; full cc-markup suite green (53 test binaries).
- 2026-12-15 FP14.markupcraft.53: MarkupCraft's OCR words and page state (M.14, ocr.js) — `ocr.rs` (languages, ocr_scale, media_box, ocr_matrix, ocr_items, ocr_summary, ocr_state, clean_ocr_state); 1 test pinned against the JS module run under node; full cc-markup suite green (52 test binaries).
- 2026-12-15 FP14.markupcraft.52: MarkupCraft's clause-traced report kit (M.14, report/calc.js) — `calc_report.rs` (meets, validate, problems_of, to_markdown, to_html with the exact report words); 1 test pinned against the JS module run under node; full cc-markup suite green (51 test binaries).
- 2026-12-15 FP14.markupcraft.51: MarkupCraft's batch links engine (M.6, batchlink.js) — `batchlink.rs` (shape_of, find_callouts with the SLASH/WORDS regexes and bubbles, sheet_views, resolve_callout with fixes, view_key, link_view_for, plan_links); regex added to cc-markup (Cargo.lock); 1 test pinned against the JS module run under node; full cc-markup suite green (50 test binaries).
- 2026-12-15 FP14.markupcraft.50: MarkupCraft's PDF form helpers (M.10, forms.js pure) — `forms.rs` (ref_id, storage_value, drawn_by_us, clean_value with the maxLen/multiline/options rules); 1 test pinned against the JS module run under node; full cc-markup suite green (49 test binaries).
- 2026-12-15 FP14.markupcraft.49: MarkupCraft's page and task problems (problems-markupcraft.js, pure) — `problems.rs` (page_problems with the render.image_failed/render.failed/ocr.done.* keys, task_problems for overdue tasks); 1 test pinned against the JS module run under node; full cc-markup suite green (48 test binaries).
- 2026-12-15 FP14.markupcraft.48: MarkupCraft's bookmark model (bookmarks.js, pure) — `bookmarks.rs` (from_sheets, clean_bookmarks with the 2000/level limit, depth 3, titles ≤200, bad page → -1, count); 1 test pinned against the JS module run under node; full cc-markup suite green (47 test binaries).
- 2026-12-15 FP14.markupcraft.46: MarkupCraft's arc geometry (the shared arcs/arcs.js, cc-arcs, M.7) — `arcs_lib.rs` (METHODS/ROLES, circle3, arcThrough, solve: all eleven methods + error codes, pointerValue, drag, sweep/start/end/mid/threePoints/endTangent); 1 test pinned against the JS module run under node; and FP14.markupcraft.47: `arc_tool.rs` (arc-tool.js: ARC_METHODS, arc_session step machine, typed_value) with its test; full cc-markup suite green (46 test binaries).
- 2026-12-15 FP14.markupcraft.45: MarkupCraft's pen markup cleaning (pen-clean.js, 0.8 EG.55) — `pen_clean.rs` (fields_for: line/ellipse/arc/rect/polygon/polyline; clean_pens: pens by sheet through sketch::clean_sketch); 1 test pinned against the JS module run under node; full cc-markup suite green (44 test binaries).
- 2026-12-15 FP14.markupcraft.44: MarkupCraft's pen sketch cleaning (stroke-clean.js, 0.8 EG.55) — `sketch.rs` (fit_circle, clean_stroke with the line/circle/arc/rect/poly rules and the ortho/right-angle squaring, clean_sketch joining ends); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.43: MarkupCraft's length arithmetic (the canonical lencalc.js, 0.6 DF.3) — `lencalc.rs` (calc with atom/name/opt, names_in, has_arithmetic, the error codes); 3 tests against the JS oracle; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.42: MarkupCraft's formula columns (M.14, tables/formula.js) — `tables_formula.rs` (clean_formulas, names_of, check_formula, with_formulas, describe_error: the unit powers, round/abs/min/max/if, bool words, chains, loops, the error words); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.41: MarkupCraft's worksheet engine finished (M.14, worksheet.js) — `worksheet.rs` gains clean_worksheet, run_worksheet, fields_of, to_csv, to_xlsx_sheet, table_layout (the JS toFixed rule); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.40: MarkupCraft's worksheet formula language (worksheet.js, part) — `worksheet.rs` (parse_expr, eval_expr, ast_to_value); 1 test pinned against the JS module run under node; full cc-markup suite green. clean_worksheet/run_worksheet/to_csv/to_xlsx_sheet/table_layout are open.
- 2026-12-15 FP14.markupcraft.39: MarkupCraft's shared workbook writer (tables/xlsx.js) — `xlsx.rs` upgraded (12 styles, typed/typedHead, currency, quotePrefix, filter, defined names, creator/created/stamp, conditional calcPr); 1 test pinned to the JS bytes; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.38: MarkupCraft's one table layout engine (tables/table.js) — `tables.rs` (clean_layout, clean_standard, with_standard, apply_layout, figure_ids, to_matrix, to_csv, to_tsv, to_sheet, elements_sheet); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.37: MarkupCraft's session-tag ids (history/ids.js) — `ids.rs` (id_number, tag_of, random_tag, open_block, next_number, take_number, saved_counter, id_numbers, narrow_ids); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.36: MarkupCraft's chunk journal (history/journal.js, pure side) — `journal.rs` (base, delta, commit, fold_chunks, recover_extras, recover_state); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.35: MarkupCraft's history amend, open steps and capture (history/history.js) — amend, begin/sync, capture/restore; 2 history tests pinned against the JS module run under node; full cc-markup suite green. ChunkHistory is complete.
- 2026-12-15 FP14.markupcraft.34: MarkupCraft's chunked undo history (history/history.js, core) — `history.rs` (ChunkHistory: reset, diff, commit with verify, undo/redo, rollback, extras, take_all/take_dirty); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.33: MarkupCraft's chunk apply (history/chunks.js apply) — the changed chunks merged in place (set/del/all, the `o:`/`e:` rebuild, the `#keys` order); 2 chunks tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.32: MarkupCraft's chunked history document (history/chunks.js, part) — `chunks.rs` (each_chunk, split, serialize_keys, join, chunk_bytes); 1 test pinned against the JS module run under node; full cc-markup suite green. `apply` and ChunkHistory are open.
- 2026-12-15 FP14.markupcraft.31: MarkupCraft's bundle expansion (bundle/plan.js expandBundles) — `expand_bundles` (the files the app takes, the failed/empty/bundle notes, the limit); 1 test pinned against the JS module run under node; full cc-markup suite green. The bundle stack is complete.
- 2026-12-15 FP14.markupcraft.30: MarkupCraft's bundle opening (bundle/read.js openBundle) — `open_bundle` (index, manifest, notes, missing, skipped; the nomanifest/format/nomodel codes); 1 test pinned against zips the JS module opened under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.29: MarkupCraft's bundle zip index (bundle/read.js ZipIndex) — `bundle_zip.rs` (ZipIndex: open, has, names, size, read); 1 test pinned against zips the JS module read under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.28: MarkupCraft's bundle manifest cleaner (bundle/read.js readManifest) — `read_manifest`/`read_manifest_text` (the checker, the notes, the cross references, the refusals); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.27: MarkupCraft's bundle reader helpers (bundle/read.js) — `bundle_read.rs` (archicad_signature, archicad_verdict, safe_entry_name, is_bundle); 1 test pinned against the JS module run under node; full cc-markup suite green. ZipIndex, read_manifest and open_bundle are open.
- 2026-12-15 FP14.markupcraft.26: MarkupCraft's bundle plan (0.8 BIM-BUNDLE-OPEN) — `bundle_plan.rs` (takes, files_in, takes_for); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.25: MarkupCraft's bundle standards (0.8 DF.12b) — `bundle_standards.rs` (standards_summary, layers_for, line_types_for, pen_sets_for); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.24: MarkupCraft's table sign-off (0.10 BK.62) — `signoff.rs` (fingerprint, make_signoff, clean_signoff, holds); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.23: MarkupCraft's report markdown blocks (report/md-blocks.js) — `md_blocks.rs` (inline, plain_text, parse_markdown); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.22: MarkupCraft's shared ui-util text helpers (0.11 PERF.74) — `uiutil.rs` (bytes, locale_number, fmt); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.21: MarkupCraft's unit preferences (0.7 UNITS) — `unitprefs.rs` (UnitPrefs: stored text, units_on, set_on/set_star/reset, choices, default_unit); 1 test pinned against the JS module run under node; full cc-markup suite green. The dialog and the event/select wiring are open.
- 2026-12-15 FP14.markupcraft.20: MarkupCraft's unit table parse and format (0.7 UNITS) — `read_number`, `parse`, `parse_to` (feet-and-inches, dms, percent/H:V/rise:run, marks), `format`; 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.19: MarkupCraft's shared unit table (0.7 UNITS, core) — `unittable.rs` (69 units, convert, to_base/from_base, unit_of_mark, unit_name, by_insunits); 2 tests pinned against the JS module run under node; full cc-markup suite green. parse/parse_to/format are open.
- 2026-12-15 FP14.markupcraft.18: MarkupCraft's picture arithmetic and selectable page text — `picture.rs` (picture_options, picture_region, region_fractions) and `textselect.rs` (words_of, word_at, between, in_box, selection_text); 2 tests pinned against the JS modules run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.17: MarkupCraft's project-level undo reporter (0.8 EG.77) — `undo_report.rs` (UndoReporter: step_done/undone/redone/on_message); 2 tests; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.16: MarkupCraft's shared geometry helpers (PERF.74) — `geomvec.rs` (vector one-liners, affine_mul) and `geom2d.rs` (point_in_polygon/ring, signed/ring area); 2 tests pinned against the JS modules run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.15: MarkupCraft's shared text helpers (0.11 PERF.74) — `util.rs` (esc, esc_xml, esc_xml_clean, csv_cell); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.14: MarkupCraft's HAZOP marks (0.8 CH.14) — `hazop.rs` (markers_from_json, hazop_markers); 1 test pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.13: MarkupCraft's redline to revision (0.8 EG.19) — `redline.rs` (build_redline, redline_file_name, clean_answers, apply_answers); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.12: MarkupCraft's drawing changes list (0.8 EG.65) — `changes.rs` (where_on, size_words, diff_text, describe_changes, changes_lines, changes_text, changes_csv_rows); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.11: MarkupCraft's review links (0.10 BK.177) — `review_link.rs` (build_pack, plan_sheets, comment_notes); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.10: MarkupCraft's voice notes and decisions (0.8 EG.66) — `voice.rs` (base_mime, clean_voice, clean_decision, recording_budget, voice_from_bytes, pinned, pin_row, add_decision); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.9: MarkupCraft's permit review comments as notes (0.8 round 3) — `permit.rs` (parse_csv, comments_from_csv, permit_notes); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.8: MarkupCraft's site progress marks (0.8 EG.39) — `progress.rs` (progress_from_json, progress_line, progress_notes); 2 tests pinned against the JS module run under node; full cc-markup suite green.
- 2026-12-15 FP14.markupcraft.7: MarkupCraft's markups sidecar — `sidecar.rs` (build_sidecar, sidecar_text, read_sidecar, apply_sidecar, last_activity); 2 sidecar tests pinned against the JS module run under node; full cc-markup suite green (52 tests). M.3's engine complete; the Tasks tab and commands are open.
- 2026-12-15 FP14.markupcraft.6: MarkupCraft's tasks in the store — set_task/clear_task/adopt_baselines/close_changed/check_tasks and the task rows (task_row, filter_tasks, task_csv_row); 4 tasks tests pass and the full cc-markup suite is green. sidecar.js and the tasks UI/commands are open.
- 2026-12-15 FP14.markupcraft.5: MarkupCraft's task model (0.8 EG.64) — `tasks.rs` (clean_assignee/element_state/link/task, clip_segments, region_snapshot, compare_region, compare_element, is_task, is_overdue); 2 tests pinned against the JS module run under node, full cc-markup suite green. The store operations, the rows and the sidecar are open.
- 2026-12-14 FP14.markupcraft.4: MarkupCraft's page sizes in the sheet view — Properties Paper/Size (named size, orientation, nearest named size) and the Sheets list's size line and "By size" grouping; the full 0.14.0 catalog overlays (1,247 English, 1,198 es-MX keys); cc-ui-egui checks clean.
- 2026-12-14 FP14.markupcraft.3: MarkupCraft 0.14.0's page sizes — `pagesize.rs` (ISO 216 A/B, ISO 269 C, ANSI and ARCH tables, `page_size`, `size_text`, `group_by_size`); 3 tests ported from the JS test pass. The interface parts are open.
- 2026-12-14 FP14.markupcraft.2: MarkupCraft's Field tab (field-ui.js): filters, list, detail form, thread, attachments by name, pins on the sheet (drawn, hit-tested, placed), CSV export, Merge through the host picker, and `markup.record` commands; cc-ui-egui checks clean. Open: BCF export of records, the remove confirmation, the file picker and the author prompt.
- 2026-12-14 FP14.markupcraft.1: MarkupCraft's field records, model and file (MarkupCraft 0.14.0's `records.js`): records.rs with cleaning, numbering, filters, merge and CSV/BCF helpers; Store `set_record` with undo; Info `/MarkupCraftRecords` pack/unpack in cc-io-markup; the 0.14.0 catalog overlays (1,247 English keys, 1,198 es-MX) in assets/lang/markupcraft/0.14.0; 9 tests pass. UI is M.2.
- 2026-12-18 FP14.takeoffcraft.213: TakeoffCraft's class edits routed on arrival (TkAdapter::apply: own/foreign class ops, inbound_wire, plain ops only off-class); lib check clean.
- 2026-12-18 FP14.takeoffcraft.212: TakeoffCraft's class edits sealed in the model stream (TkLive::local_steps sealed_step, other_presence, ClassUi.session/me from the session); lib check clean.
- 2026-12-18 FP14.takeoffcraft.211: TakeoffCraft's class room inbound ops (takeofflive::apply_ops, takeoffclass::inbound_wire: foreign_route, open_wire, ingest, finish_snapshot, helper); lib check clean.
- 2026-12-18 FP14.takeoffcraft.210: TakeoffCraft's class room sealed steps (takeoffclass::sealed_step: route_mode, shared_dir/shared_c, SealedEdits add/payload/set_inv, seal_wire; ClassUi.me/edits); lib check clean.
- 2026-12-18 FP14.takeoffcraft.209: TakeoffCraft's class room 1 s tick (takeoffclass::tick_class: gate + tick_plan; enter_pending with new keys, host name); lib check clean.
- 2026-12-18 FP14.takeoffcraft.208: TakeoffCraft's Back restoring the teacher's own snapshot (ClassUi.own, takeoff_snapshot, apply_copy); lib check clean.
- 2026-12-18 FP14.takeoffcraft.207: TakeoffCraft's Look in loading the copy (takeoffclass::live_panel → apply_copy); lib check clean.
- 2026-12-18 FP14.takeoffcraft.206: TakeoffCraft's applying a class copy (`takeofflive::apply_copy`: snapshot load + kept ops applied); lib check clean.
- 2026-12-18 FP14.takeoffcraft.205: TakeoffCraft's presence body (sp, cur, sel via points_box, cmd, vw/ld from follow_mine + cls/cr); lib check clean.
- 2026-12-18 FP14.takeoffcraft.204: TakeoffCraft's presence with the class fields (TkLive::presence: sp, cur + cls/cr from class_presence); lib check clean.
- 2026-12-18 FP14.takeoffcraft.203: TakeoffCraft's class room keys and sealed wires (`start_class`, `class_presence`, `seal_wire`, `open_wire`); lib check clean.
- 2026-12-18 FP14.takeoffcraft.202: TakeoffCraft's class room panel thumbnails (Thumbs cache, 96x60 contained PNG/JPEG; WebP keeps the placeholder); lib check clean.
- 2026-12-18 FP14.takeoffcraft.201: TakeoffCraft's class room sealed JSON payloads (`cc_live::classroom::{seal_json, open_json}`); 3 classroom tests pass.
- 2026-12-18 FP14.takeoffcraft.200: TakeoffCraft's class room controller state (`ClassCtl`: start/end/enter_pending/accept/leave/look_in/back_to_class/help_on/help_off/publish); 14 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.199: TakeoffCraft's class room sealed payloads (`snap_payloads`, `big_payload`, `thumb_payload`, `help_payload`); 13 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.198: TakeoffCraft's class room panel called from the live session (`takeoffclass::live_panel`, ClassUi on UiApp); lib check clean.
- 2026-12-17 FP14.takeoffcraft.197: TakeoffCraft's class room panel widget (`takeoffclass::panel`, `ClassUi`, `ClassAct`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.196: TakeoffCraft's class room panel view model (`toggle_text`, `banner_text`, `card_bits`, `card_actions`, `card_can_look`, `cr_word`); 12 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.195: TakeoffCraft's class room upkeep tick (`tick_plan`, `TICK_EVERY`, `peer_join_publish`, `welcome_snapshot`); 11 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.194: TakeoffCraft's class room presence and snapshot cadence (`presence_cls`, `publish_needed`, `maybe_snapshot`, `snapshot_plan`); 10 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.193: TakeoffCraft's class room snapshot inflate (`finish_snapshot`); 9 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.192: TakeoffCraft's class room sealed edits (`SealedEdits`: add/has/ops/set_inv/payload); 8 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.191: TakeoffCraft's class room route decisions (`route_mode`, `shared_c`, `shared_dir`, `help_active`); 7 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.190: TakeoffCraft's class room foreign-op routing (`foreign_route`, `MAX_KEEP`); 6 live_classroom tests pass. Web storage Kv unported (native app; maybe not relevant; decide with Richard).
- 2026-12-17 FP14.takeoffcraft.189: TakeoffCraft's class room ingest (`live_classroom::{Ingest, ingest}`); 5 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.188: TakeoffCraft's class room wrapper helpers (`live_classroom::{is_own, validate_ops}`); 4 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.187: TakeoffCraft's class room room keys (`cc_live::classroom`: room_of/hex/unhex/room_key); 2 classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.186: TakeoffCraft's class room roster (`others_of`/`roster`/`counts`/`can_start`); 3 live_classroom tests pass.
- 2026-12-17 FP14.takeoffcraft.185: TakeoffCraft's follow chip (Following {name}/note + Stop, leader's ask + Follow); lib check clean.
- 2026-12-17 FP14.takeoffcraft.184: TakeoffCraft's follow tick (FollowView trait, follow_mine/step2d/go_space, follow_tick from the sheet view); 5 live_follow tests pass.
- 2026-12-17 FP14.takeoffcraft.183: TakeoffCraft's people list Follow/Stop buttons and takeoff.live.follow/follow-stop commands; lib check clean.
- 2026-12-17 FP14.takeoffcraft.182: TakeoffCraft's follow tracker (`live_follow::FollowTracker`: follow/stop/leader_now/track); 5 live_follow tests pass.
- 2026-12-17 FP14.takeoffcraft.181: TakeoffCraft's key modifier guards (f/w/+/-/3 need no command and no Alt); lib check clean.
- 2026-12-17 FP14.takeoffcraft.180: TakeoffCraft's people list presence line in the Live window (person_rows + person_line); lib check clean.
- 2026-12-17 FP14.takeoffcraft.179: TakeoffCraft's Path tool p key and per-segment Ctrl+Z (path_trim); lib check clean.
- 2026-12-17 FP14.takeoffcraft.178: TakeoffCraft's class room crypto (`cc_live::classroom`: new_key_pair, pair_key, seal, open); 1 classroom test passes.
- 2026-12-17 FP14.takeoffcraft.177: TakeoffCraft's class room teacher store (`live_classroom::ClassStore`) and `msgpack_len::packed_len`; live_classroom 2 tests, msgpack_len 1 test pass.
- 2026-12-17 FP14.takeoffcraft.176: TakeoffCraft's camera marks piping (`live_presence::camera_marks`); 14 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.175: TakeoffCraft's camera glyph drawing (`presenceoverlay::draw_cameras`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.174: TakeoffCraft's camera glyph geometry (`live_presence::camera_glyph`); 13 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.173: TakeoffCraft's eased presence pointers (OverlayState::frame driven each frame in the sheet view); lib check clean.
- 2026-12-17 FP14.takeoffcraft.172: TakeoffCraft's presence overlay wired into the sheet view (page_at + presence_overlay + draw_presence); lib check clean.
- 2026-12-17 FP14.takeoffcraft.171: TakeoffCraft's workspace view entries (`workspace_takeoff::view_entry`); 2 workspace_takeoff tests pass.
- 2026-12-17 FP14.takeoffcraft.170: TakeoffCraft's presence overlay drawing (`presenceoverlay::draw_presence`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.169: TakeoffCraft's presence overlay geometry (`presence_arrow`, `label_place`, `camera_label_x`); 12 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.168: TakeoffCraft's people list words (`person_who`, `person_follow_label`); 11 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.167: TakeoffCraft's Path tool overlay (hover dashes, picked paths with vertices/gap rings, tolerance circles); lib check clean.
- 2026-12-17 FP14.takeoffcraft.166: TakeoffCraft's Path tool UI (path click/hover/keys + status report + Enter commit); lib check clean.
- 2026-12-17 FP14.takeoffcraft.165: TakeoffCraft's Path tool state (`pick_ui::PathTool`: click/hover/cycle/trim/step_gap); 1 pick_ui test passes.
- 2026-12-17 FP14.takeoffcraft.164: TakeoffCraft's threeFollow camera snap/apply (`three_follow_snap`/`three_follow_apply`); 4 live_follow tests pass.
- 2026-12-17 FP14.takeoffcraft.163: TakeoffCraft's autosave heartbeats + live-session checks (live_sessions/orphans in autosave_offer); lib check clean.
- 2026-12-17 FP14.takeoffcraft.162: TakeoffCraft's recovery dialog wired (autosave_offer + recovery_window, Recover/Discard/Discard all/Not now); lib check clean.
- 2026-12-17 FP14.takeoffcraft.161: TakeoffCraft's autosave wired into the takeoff (`autosave_tick` from `sync_takeoff`: journal follow, change wait, due writes); lib check clean.
- 2026-12-17 FP14.takeoffcraft.160: TakeoffCraft's autosave document state (`TakeoffDoc`: changed/save/rename/clean/close); 21 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.159: TakeoffCraft's journal write driver (`write_journal`, `put_big`/`get_big`/`del_record` over the Store); 20 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.158: TakeoffCraft's autosave journal records (`journal_base_record`/`journal_delta_record`/base-state helpers); 19 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.157: TakeoffCraft's typed-quantity new item form (type.fixed radio); lib check clean.
- 2026-12-17 FP14.takeoffcraft.156: TakeoffCraft's typed-quantity item fields (fixedFields: qty, bid area picker, origin line); lib check clean.
- 2026-12-17 FP14.takeoffcraft.155: TakeoffCraft's settings display choices (`settings_ui`: len/temp mode, field unit, len field/hint, ftIn, areaShow); 1 settings_ui test passes.
- 2026-12-17 FP14.takeoffcraft.154: TakeoffCraft's bundle targets for models/drawings (BimCraft model+dwg+pdf, CadCraft dwg); lib check clean.
- 2026-12-17 FP14.takeoffcraft.153: TakeoffCraft's project bundle open path (`expand_bundles` in `open_file`, TakeoffCraft/MarkupCraft targets); lib check clean.
- 2026-12-17 FP14.takeoffcraft.152: TakeoffCraft's people list row lines (`live_presence::person_bits`/`person_line`); 10 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.151: TakeoffCraft's desktop folder driver (`autosave::folder_kv`); 18 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.150: TakeoffCraft's key-value autosave driver (`KvOp`/`Kv`/`KvStore`); 17 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.149: TakeoffCraft's autosave store driver trait (`autosave::Store`, implemented by MemoryStore); 16 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.148: TakeoffCraft's follow journal (`journal::FollowJournal` epoch/base/delta over the current ChunkJournal); 5 journal tests pass.
- 2026-12-17 FP14.takeoffcraft.147: TakeoffCraft's autosave document close/rename (DocState.close/rename/name); 15 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.146: TakeoffCraft's journal base choice (`journal_full`/`journal_epoch_changed`, JOURNAL limits); 14 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.145: TakeoffCraft's autosave PDF hooks (`AUTOSAVE_PDF_MAX`, `takeoff_meta`, `takeoff_extras`); 13 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.144: TakeoffCraft's journal hook setters (`ChunkJournal`/`ObjectJournal` set_view/set_revive); 4 journal tests pass.
- 2026-12-17 FP14.takeoffcraft.143: TakeoffCraft's ChunkHistory view/revive hooks (`ChunkHistory.view`/`revive` through reset/diff/swap); 3 history tests pass.
- 2026-12-17 FP14.takeoffcraft.142: TakeoffCraft's chunks view/revive hooks (`chunks::Hooks`, `*_with` functions); 3 chunks tests pass.
- 2026-12-17 FP14.takeoffcraft.141: TakeoffCraft's presence overlay state (`presence_others`, `OverlayState` easing pointers/cameras); 9 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.140: TakeoffCraft's presence overlay data (`live_presence::presence_overlay`); 8 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.139: TakeoffCraft's chunk journal holder (`ChunkJournal`: kind/epoch/base/delta/commits); 3 journal tests pass.
- 2026-12-17 FP14.takeoffcraft.138: TakeoffCraft's class room helpers (`live_classroom`: limits, wire_op/is_cls_op, check_wire_ops, ago_parts); 1 live_classroom test passes.
- 2026-12-17 FP14.takeoffcraft.137: TakeoffCraft's workspace adapter tables (`workspace_takeoff`: MAP/TOOLBOX/MORE_OF/TOOL_CMD, view_kind); 1 workspace_takeoff test passes.
- 2026-12-17 FP14.takeoffcraft.136: TakeoffCraft's people list rows (`live_presence::person_rows`); 7 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.135: TakeoffCraft's people list order (`live_presence::people_order`); 6 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.134: TakeoffCraft's `w` fit-width (`PdfView::fit_width`, the `w` key); lib check clean.
- 2026-12-17 FP14.takeoffcraft.133: TakeoffCraft's fit/zoom/3D keys (f, +/=/- about the view centre, 3); 1 keys_ui test passes.
- 2026-12-17 FP14.takeoffcraft.132: TakeoffCraft's tool key shortcuts (`keys_ui`, single-key tool keys in the sheet view); 1 keys_ui test passes.
- 2026-12-17 FP14.takeoffcraft.131: TakeoffCraft's autosave recovery dialog state (`autosave::Recovery`); 12 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.130: TakeoffCraft's picked geometry highlight (hover and picked outlines/fills in the sheet view); lib check clean.
- 2026-12-17 FP14.takeoffcraft.129: TakeoffCraft's quantities file picker (`takeoff.quantities pick`, `takeoff_quantities_import`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.128: TakeoffCraft's Pick lines (`cad_ui::GeomTool`, `cadgeom` tool, geometry bar, Add/Clear); 5 cad_ui tests pass.
- 2026-12-17 FP14.takeoffcraft.127: TakeoffCraft's live camera helpers (`camera_mark`, `three_to_screen`/`three_to_model`, `cameras_on`); 5 live_presence tests pass.
- 2026-12-17 FP14.takeoffcraft.126: TakeoffCraft's drawing layers panel and inside counts (`cad_ui` layer helpers, `set_cad_layer`, `takeoff.cad layer`); 4 cad_ui tests pass.
- 2026-12-17 FP14.takeoffcraft.125: TakeoffCraft's Count from the drawing (retained CAD set, `cad_ui::CountDialog`, `add_counted`, dialog); 3 cad_ui tests pass.
- 2026-12-17 FP14.takeoffcraft.124: TakeoffCraft's Quantities table (By item / By sheet / By area modes in the panel); lib check clean.
- 2026-12-17 FP14.takeoffcraft.123: TakeoffCraft's journal adapters (`chunk_journal_base`/`chunk_journal_delta`, `ObjectJournal`); 2 journal tests pass.
- 2026-12-17 FP14.takeoffcraft.122: TakeoffCraft's quantities file import on open (`import_message`, open_file); 3 fixedqty tests pass.
- 2026-12-17 FP14.takeoffcraft.121: TakeoffCraft's drawings open as sheets (`PdfView::open_cad_file`, `cad_sheet_labels`); 2 cadpdf tests pass.
- 2026-12-17 FP14.takeoffcraft.120: TakeoffCraft's Tags toolbar button (opens the Tag schedule dialog); lib check clean.
- 2026-12-17 FP14.takeoffcraft.119: TakeoffCraft's sheet bar size label (`pagesize::size_label`, panel wiring); 5 pagesize tests pass.
- 2026-12-17 FP14.takeoffcraft.118: TakeoffCraft's live presence helpers (`person_colour`, `clean_name`, `presence_body`, `read_presence`, `cap_boxes`, `points_box`, `box_rect`, `ease`); 4 tests pass.
- 2026-12-17 FP14.takeoffcraft.117: TakeoffCraft's autosave records/load/discard (`records`, `load_record`, `discard`); 11 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.116: TakeoffCraft's live follow view helpers (`view_body`, `fit_units`, `same_2d`, `same_3d`, `ago_key`); 3 tests pass.
- 2026-12-17 FP14.takeoffcraft.115: TakeoffCraft's autosave big records (`put_big`/`get_big`/`del_big`/`del_record`); 10 autosave tests pass.
- 2026-12-17 FP14.takeoffcraft.114: TakeoffCraft's bid package sheets from a drawing (`package_sheets_pdf` CAD branch); 2 bidsheets tests pass.
- 2026-12-17 FP14.takeoffcraft.113: TakeoffCraft's tag schedule dialog (`takeofftagqty.rs`, `tagqty::Picker`); 4 tagqty tests pass.
- 2026-12-17 FP14.takeoffcraft.112: TakeoffCraft's CAD sheets PDF and state remap (`cc_io_takeoff::cadpdf`); 2 tests pass.
- 2026-12-17 FP14.takeoffcraft.111: TakeoffCraft's autosave apply-interval helper; 8 tests pass.
- 2026-12-17 FP14.takeoffcraft.110: TakeoffCraft's `takeoff.learn repeat` command; lib check clean.
- 2026-12-17 FP14.takeoffcraft.109: TakeoffCraft's learn commands (list/use/forget/clear); lib check clean.
- 2026-12-17 FP14.takeoffcraft.108: TakeoffCraft's autosave document timing state (`DocState`); 7 tests pass.
- 2026-12-17 FP14.takeoffcraft.107: TakeoffCraft's autosave save-wait helper; 6 tests pass.
- 2026-12-17 FP14.takeoffcraft.106: TakeoffCraft's page-size name labels (`size_name`, `size_name_orient`); 5 pagesize tests pass.
- 2026-12-17 FP14.takeoffcraft.105: TakeoffCraft's Page sizes rows wired into XLSX export (`page_size_rows`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.104: TakeoffCraft's workbook Page sizes sheet (`page_sizes_sheet`, `estimate_sheets_with_page_sizes`); export test passes.
- 2026-12-17 FP14.takeoffcraft.103: TakeoffCraft's page-size row builder (`page_size_rows`); 4 pagesize tests pass.
- 2026-12-17 FP14.takeoffcraft.102: TakeoffCraft's journal meta now sits beside the copy (JS shape); journal test passes.
- 2026-12-17 FP14.takeoffcraft.101: TakeoffCraft's autosave live-session helper; 5 tests pass.
- 2026-12-17 FP14.takeoffcraft.100: TakeoffCraft's in-memory autosave store (`MemoryStore`); 4 tests pass.
- 2026-12-17 FP14.takeoffcraft.99: TakeoffCraft's autosave orphan selection (`orphans` keep/drop); 3 tests pass.
- 2026-12-17 FP14.takeoffcraft.98: TakeoffCraft's autosave split/publicRec helpers; 2 tests pass.
- 2026-12-17 FP14.takeoffcraft.97: TakeoffCraft's autosave interval/size/key helpers (`autosave.rs`); test passes.
- 2026-12-17 FP14.takeoffcraft.96: TakeoffCraft's split-view geometry (`viewports.rs`, pane boxes/seeds/Split); test passes.
- 2026-12-17 FP14.takeoffcraft.95: TakeoffCraft's text imports for quantities/tag-schedule/supply/carbon; lib check clean.
- 2026-12-17 FP14.takeoffcraft.94: TakeoffCraft's carbon item selection links; lib check clean.
- 2026-12-17 FP14.takeoffcraft.93: TakeoffCraft's carbon factor file picker/export and dialog words; lib check clean.
- 2026-12-17 FP14.takeoffcraft.92: TakeoffCraft's Supply dialog file picker (`eg51.add`, `takeoff_supply_import`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.91: TakeoffCraft's supply order CSV export (`order_csv`, dialog button, `takeoff.supply order-csv`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.90: TakeoffCraft's Supply dialog (`takeoffsupply.rs`, source list/check summary); lib check clean.
- 2026-12-17 FP14.takeoffcraft.89: TakeoffCraft's supply state/import/check commands (`set_supply`, `takeoff.supply`); tests pass.
- 2026-12-17 FP14.takeoffcraft.88: TakeoffCraft's follow-the-star temperature mode (`temp_bare`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.87: TakeoffCraft's temperature display mode (`takeoff.temp`, `takeoffcraft.tempShow`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.86: TakeoffCraft's review bar/next flag now includes unseen marks and marks shown marks seen; lib check clean.
- 2026-12-17 FP14.takeoffcraft.85: TakeoffCraft's review-seen model/commands (`mark_seen`/`is_seen`, `takeoff.review`); tests pass.
- 2026-12-17 FP14.takeoffcraft.84: TakeoffCraft's temperature parse/format helpers and item temp field (`item_note` 3 tests); lib check clean.
- 2026-12-17 FP14.takeoffcraft.83: TakeoffCraft's item qty/given/area/note field editing; lib check clean.
- 2026-12-17 FP14.takeoffcraft.82: TakeoffCraft's unit preferences persisted in UI settings (`takeoffcraft.units`); lib check clean.
- 2026-12-17 FP14.takeoffcraft.81: TakeoffCraft's shared length-unit marks in typed lengths (`unittable::parse_to` fallback); test passes.
- 2026-12-17 FP14.takeoffcraft.80: TakeoffCraft carbon state/preset tests (`tests/carbon_state.rs`, 1 passed).
- 2026-12-17 FP14.takeoffcraft.79: TakeoffCraft's carbon factor import (`takeoff.carbon import:PATH`) and table export; lib check clean.
- 2026-12-17 FP14.takeoffcraft.78: TakeoffCraft's carbon dialog (`takeoffcarbon.rs`, factor picks, module switches, CSV/price-table exports); lib check clean.
- 2026-12-17 FP14.takeoffcraft.77: TakeoffCraft's carbon state (`read_carbon`/`write_carbon`, `set_carbon`) and `takeoff.carbon` export commands; lib check clean.
- 2026-12-17 FP14.takeoffcraft.76: TakeoffCraft's Settings › Units dialog (`takeoffunits.rs`, `takeoff.units`), and 1:75/1:150 scale presets; lib check clean.
- 2026-12-17 FP14.takeoffcraft.75: TakeoffCraft's `takeoff.quantities` and `takeoff.tagqty` import commands (host read, tagqty build/guess, fixedqty import); lib check clean.
- 2026-12-17 FP14.takeoffcraft.74: TakeoffCraft's typed-length arithmetic (`units::parse_length` over `lencalc::calc`, calc.err keys; test `item_note` 2 passes).
- 2026-12-17 FP14.takeoffcraft.70: TakeoffCraft's sign-off and hand-over UI/commands (`takeoffsignoff.rs`, `takeoff.signoff`, model methods, EN/ES keys); lib check clean.
- 2026-12-17 FP14.takeoffcraft.69: TakeoffCraft's estimate sign-off and hand-over engine (`signoff.rs`, `estimate_signoff.rs`, `flag_no_rate`/`noRate`); test `estimate_signoff` passes.
- 2026-12-17 FP14.takeoffcraft.73: TakeoffCraft's arc ten-method UI and shared arcs library (`markuparc.rs` `tkarc`, `takeofftools/takeoffedit/takeoffsnap`, `takeoff.arc method:`, EN/ES keys); lib check clean.
- 2026-12-17 FP14.takeoffcraft.72: TakeoffCraft's item note and temperature fields in normal_item/estimate/update.
- 2026-12-17 FP14.takeoffcraft.71: TakeoffCraft's count-everything plan-set run (`run_count_all`, `blank`).
- 2026-12-17 FP14.takeoffcraft.65: TakeoffCraft's bids panel and send dialog (`takeoffbids.rs`, `takeoff.bids`).
- 2026-12-17 FP14.takeoffcraft.64: TakeoffCraft's bids UI state and send/get-prices flow (`bids_ui.rs`).
- 2026-12-17 FP14.takeoffcraft.63: TakeoffCraft's qchg record in project read/write and `carry_marks_qchg`.
- 2026-12-17 FP14.takeoffcraft.62: TakeoffCraft's quantity-change PDF (`qchanges_pdf.rs`, 2 node-oracle tests).
- 2026-12-17 FP14.takeoffcraft.61: TakeoffCraft's model takeoff panel and 3D view (`takeoffmodel.rs`, `takeoff.model.*`; 2 tests).
- 2026-12-17 FP14.takeoffcraft.68: TakeoffCraft's legend image reader and symbol search — legend.rs strip_rules/read_legend/ink_bands/likeness_raster/distinct_turns/search_sheet; node-oracle test tests/legendimg.rs.
- 2026-12-17 FP14.takeoffcraft.67: TakeoffCraft's symbol-match image helpers — matchbox.rs Raster/to_ink/crop/rot90/rotate/ANY_ANGLES/blur/trim/template_problem/integrals/ncc_peaks/find_symbol; node-oracle test tests/matchimg.rs.
- 2026-12-17 FP14.takeoffcraft.66: TakeoffCraft's remaining 0.14.0 help topics — 29 missing English help files added and registered (70 topics).
- 2026-12-17 FP14.takeoffcraft.59–.60: TakeoffCraft's xlsx reader (xlsx_read.rs, 4 tests) and apply-learned prices (learn_apply.rs, 3 tests).
- 2026-12-17 FP14.takeoffcraft.53–.57: TakeoffCraft's shared shell models — chunks/history/journal/ids, ifc_journal/undo_report, myobj_folders/myobj_client, lasso_core/wheel_pad/input_mouse, bundle_plan/read/standards/zip (miniz_oxide); 26 tests.
- 2026-12-17 FP14.takeoffcraft.52: TakeoffCraft's model 3D view math (`modeltakeoff/view3d.js`) — `model_view.rs` (vec/matrix, camera/home/eye, ray_at, pick_at, orbit/pan/zoom, fit/reset/focus, view_projection, summary); 4 node-oracle tests.
- 2026-12-17 FP14.takeoffcraft.51: TakeoffCraft's model takeoff panel model (`modeltakeoff/panel.js`) — `model_panel.rs` (PanelState, regroup/shown, file/add_file, colors/paint, picked_part, selection, CSV texts, render_view); 6 tests; quantity_items count-note order matches JS.
- 2026-12-17 FP14.takeoffcraft.50: TakeoffCraft's CAD set (`cadset.js` pure part) — `cadset.rs` (sniff, open_cad, build_set, xrefs, placeRef/sheetRefs/toDrawing, cad_linework); 2 node-oracle tests; cc-takeoff now depends on cc-io-dwg.
- 2026-12-17 FP14.takeoffcraft.49: TakeoffCraft's CAD count (`cadcount.js`) — `cadcount.rs` (drawing units, read_text, Index/index_drawing, walk_inside, count_blocks/shapes/texts, catalog, hidden_layers, nearest_ref); 4 node-oracle tests.
- 2026-12-17 FP14.takeoffcraft.48: TakeoffCraft's CAD count marks (`cadmarks.js`) — `cadmarks.rs` (vp_matrix, place_ref, plan_marks/plan_marks_with_key); 3 node-oracle tests.
- 2026-12-17 FP14.takeoffcraft.47: TakeoffCraft's CAD takeoff geometry (`cadgeom.js`) — `cadgeom.rs` (collect_geometry/limits, hit_test, in_window, marks_for, totals); 3 node-oracle tests.
- 2026-12-15 FP14.takeoffcraft.46: TakeoffCraft's model read (K.8, modeltakeoff/read.js) — `model_read.rs` over `cc_io_ifc`: project/storeys/unit scales/types/property+quantity sets/materials/geometry loop/Measure/f32 mesh chunks/budget/box fallbacks/spaces; 4 tests pinned against the JS module run under node (full model, meshes, 100-triangle budget, manifold openings); full cc-takeoff suite green (46 test binaries).
- 2026-12-15 FP14.takeoffcraft.45: TakeoffCraft's model read helpers (K.8, modeltakeoff/read.js) — `model_read.rs` (MESH_BUDGET, box_mesh, linear_class); 1 test pinned against the JS module run under node; full cc-takeoff suite green (45 test binaries).
- 2026-12-15 FP14.takeoffcraft.44: TakeoffCraft model takeoff — direction recorded: `modeltakeoff/read.js` is ported over the shared Rust IFC reader `lib/io-ifc` (cc_io_ifc) instead of WebIFC; K.8 plan row and gaps note (docs only).
- 2026-12-15 FP14.takeoffcraft.43: TakeoffCraft's model rows (K.8, modeltakeoff/rows.js) — `model_rows.rs` (GROUPS/BY/KIND_UNITS/MAX_ITEMS, group_of, group_rows for type/class/level/material/layer/size, size_text, group_label/row_label, quantity_items, quantities_file, rows_csv, openings_schedule/openings_csv, compare); 1 test pinned against the JS module run under node; full cc-takeoff suite green (44 test binaries).
- 2026-12-15 FP14.takeoffcraft.42: TakeoffCraft's model element measure (K.8, modeltakeoff/measure.js) — `model_measure.rs` (WELD, Measure add/done, measure_mesh: weld/closed test, surface/volume/open, plan/slope/side/sideExact, run/thick/height/long, Jacobi long axis); 1 test pinned against the JS module run under node; full cc-takeoff suite green (43 test binaries).
- 2026-12-15 FP14.takeoffcraft.41: TakeoffCraft's model picking (K.8, modeltakeoff/pick.js) — `model_pick.rs` (ray_box, ray_triangle, pick_element); 1 test pinned against the JS module run under node; full cc-takeoff suite green (42 test binaries).
- 2026-12-15 FP14.takeoffcraft.40: TakeoffCraft's learn store complete (K.3, learn.js) — `learn.rs` second half (learn_symbol, symbol_used, save_set, save_repeat, forget, forget_all, merge_learn, read_learn with the i18n warnings, write_learn, the id minting); 1 test pinned against the JS module run under node with Math.random stubbed; full cc-takeoff suite green (41 test binaries).
- 2026-12-15 FP14.takeoffcraft.39: TakeoffCraft's learn store, deterministic half (K.3, learn.js) — `learn.rs` (LEARN_LIMITS/SAME_SYMBOL/KINDS, empty_learn/learned_count, to_base64/from_base64, pack_template/unpack_template, template_ncc, set_item, set_plan, job_key, used_assemblies, with_job, rank_assemblies, learned_rows, asm_id, search_scales, repeat_used); 1 test pinned against the JS module run under node; full cc-takeoff suite green (40 test binaries).
- 2026-12-15 FP14.takeoffcraft.38: TakeoffCraft's finishes (K.9, quantities/finishes.js) — `finishes.rs` (cleanFinishes/cleanCoat with the error codes, fewestCans, offcutPool, tileCount with the clip areas, tilesToOrder, surfaceOf with the tile/coat materials and the set_out callback, roomFinishes producing rows and totals, sumMaterials/sumPaint); 1 test pinned against the JS module run under node; full cc-takeoff suite green (40 test binaries).
- 2026-12-15 FP14.takeoffcraft.37: TakeoffCraft's measurement-methods engine (K.9, quantities/methods.js) — `methods.rs` (clean_method with the error codes, read_method_file, builtin/default/find/isDefault, method_rule with fallback/unheld, method_masonry, reveals_of, TEXT and the English text functions); 1 test pinned against the JS module run under node; full cc-takeoff suite green (39 test binaries).
- 2026-12-15 FP14.takeoffcraft.36: TakeoffCraft's measurement-method packs (data) (K.9, quantities/method-packs.js) — `method_packs.rs` (the five packs verbatim, packs(), pack_ids()); 1 test pinned against the JS module run under node; full cc-takeoff suite green (38 test binaries).
- 2026-12-15 FP14.takeoffcraft.35: TakeoffCraft's measuring rules (K.9, quantities/rules.js) — `rules.rs` (RULES texts, measure, wall_side with the minArea rules and cut, deducts, outline_area, finish_faces, add_measures); 1 test pinned against the JS module run under node; full cc-takeoff suite green (37 test binaries).
- 2026-12-15 FP14.takeoffcraft.34: TakeoffCraft's curtains and blinds (K.9, quantities/curtains.js) — `curtains.rs` (clean settings/document with the errors, choice_for, group_rods, curtain_for with the rod/widths/cut/tape/hooks sums, blind_for, curtain_rows); 1 test pinned against the JS module run under node; full cc-takeoff suite green (36 test binaries).
- 2026-12-15 FP14.takeoffcraft.33: TakeoffCraft's wallpaper rolls (K.9, quantities/rolls.js) — `rolls.rs` (clean_rolls, strips_for with the walk/zones/openings/half-drop phase, cut_plan with marks and short pieces); 1 test pinned against the JS module run under node; full cc-takeoff suite green (35 test binaries).
- 2026-12-15 FP14.takeoffcraft.32: TakeoffCraft's wall junctions (K.9, quantities/junctions.js) — `junctions.rs` (junction_cuts: corners/tees/crossings, face+overlap length/area, ends; cut_for); 1 test pinned against the JS module run under node; full cc-takeoff suite green (34 test binaries).
- 2026-12-15 FP14.takeoffcraft.31: TakeoffCraft's door and window casings (K.9, quantities/casings.js) — `casings.rs` (clean_casings, stock_pieces, casings_of with the sides, mitred cuts and jamb extensions); 1 test pinned against the JS module run under node; full cc-takeoff suite green (33 test binaries).
- 2026-12-15 FP14.takeoffcraft.30: TakeoffCraft's typed data (K.9, quantities/typedata.js) — `typedata.rs` (basis lists/labels, clean_type_data with the error codes, rate_quantity, money, rate_amount, the text helpers); 1 test pinned against the JS module run under node; full cc-takeoff suite green (32 test binaries).
- 2026-12-15 FP14.takeoffcraft.29: TakeoffCraft's masonry quantities (K.9, quantities/masonry.js) — `masonry.rs` (masonry_leaves, units_per_area, widths_across, masonry_of: per-leaf units and mortar, waste type/method/none, order rounding); 1 test pinned against the JS module run under node; full cc-takeoff suite green (31 test binaries).
- 2026-12-15 FP14.takeoffcraft.28: TakeoffCraft's count-everything pure parts (K.5) — `matchbox.rs` (iou, suppress, work_scale), `legend.rs` (group_labels, likeness, keep_best, tally, render_scales, run_scale), `countall.rs` (decide, without, plan_items, sheet_links); 1 test pinned against the JS modules run under node; full cc-takeoff suite green. The image parts of match.js/legend.js and runCountAll are open.
- 2026-12-15 FP14.takeoffcraft.27: TakeoffCraft's unit table and unit preferences (K.2, shared unit-table.js and unit-prefs.js) — `unittable.rs` (the 69 units, convert/parse/format, marks, InsUnits), `unitprefs.rs` (UnitPrefs: from_stored/stored, on/star, choices, default_unit); 5 tests (the shared oracles); full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.26: TakeoffCraft's formula columns (K.9, tables/formula.js) — `tables_formula.rs` (clean_formulas, names_of, check_formula, with_formulas, describe_error: the unit powers, round/min/max/if, bool words, chains, loops, the error words); 1 test pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.25: TakeoffCraft's worksheet engine (K.9, worksheet.js) — `worksheet.rs` (the formula language, clean_worksheet, run_worksheet, fields_of, to_csv, to_xlsx_sheet, table_layout; the JS toFixed rule); 1 test pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.24: TakeoffCraft's bid package sheets PDF (K.19) — `cc_io_takeoff::bidsheets` (package_sheets_pdf, merge_pages: picked pages of the marked files merged into one PDF, references remapped, streams kept); 1 test; full cc-takeoff and cc-io-takeoff suites green.
- 2026-12-15 FP14.takeoffcraft.23: TakeoffCraft's bid request line (K.19) — `bidsend::request_text` with `locale_datetime`/`iso_ms` (en-US and es-MX medium date + short time on the app's zone, the catalog's plural words); 1 test pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.22: TakeoffCraft's desktop bid transport (K.19) — `cc_live::bids::BidsHttp` (BidsTransport over cc_live::http; cc_live depends on cc-takeoff); 1 test with a BidsClient over a loopback stub server.
- 2026-12-15 FP14.takeoffcraft.21: TakeoffCraft's bid client and the desktop HTTP transport (K.19) — `bidsend::BidsClient` over a `BidsTransport` trait (8 methods, BidsError), `cc_live::http` (std::net HTTP/1.1 client: GET/POST, Bearer, JSON, chunked, bounded); 2 tests (JS oracle + loopback stub); full cc-takeoff suite green, cc-live http test green.
- 2026-12-15 FP14.takeoffcraft.20: TakeoffCraft's office layout of the estimate (0.10 BK.149) — `tables.rs` (the one layout engine), `defaults.rs` (the Default Policies hook, schedule_standard), `estimate_layout.rs` (estimate_table, sheet_table, lay_out, estimate_layout, sheet_layout, layout_answer); 1 test pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.19: TakeoffCraft's bid-package send helpers — `bidsend.rs` (scope_lines, package_payload with ISO due/opens, parse_invitees); 2 tests pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.18: TakeoffCraft's bid packages on the website and the prices back — clean_requests/add_request and merge_review (sealed/waiting, added/updated by revision, declined, late, one undo step); 4 level tests and the full cc-takeoff suite pass.
- 2026-12-15 FP14.takeoffcraft.17: TakeoffCraft's tag schedule — `tagqty.rs` (parse_num, read_schedule, guess, build into a cadcraft-quantities file) with 2 tests pinned against the JS module run under node; full cc-takeoff suite green.
- 2026-12-15 FP14.takeoffcraft.16: TakeoffCraft's chosen bid in the estimate — `level::apply_awards` (awarded rows drop extensions with ownTotal/awarded, left-out items stay at our cost, one subcontract row per award, totals recomputed); 3 level tests and the full cc-takeoff suite pass.
- 2026-12-15 FP14.takeoffcraft.15: TakeoffCraft's bid packages, leveling and awards, in part — `level.rs` (clean_bid(s), bid_packages, leveling with plugs/low, package_csv, add/update/remove bid, clean_awards, set_award); 2 level tests pass and the full cc-takeoff suite is green. apply_awards, merge_review and the panel are open.
- 2026-12-15 FP14.takeoffcraft.14: TakeoffCraft's quantities from another app — `fixedqty.rs` (read_quantities, find_imported, import_quantities one undo step with typed quantities / count items and origins, origin_text); 2 tests pinned against the JS module run under node pass and the full cc-takeoff suite is green.
- 2026-12-15 FP14.takeoffcraft.13: TakeoffCraft's given counts and the typed quantity in its bid area — `quantities` Q.fixed with the area/exclude filter, count `given` + origin in `normal_item`/estimate/update, item vars using the filtered qty; 4 fixed_items tests pass and the full cc-takeoff suite is green.
- 2026-12-15 FP14.takeoffcraft.12: TakeoffCraft 0.6's typed quantities — the `fixed` item type in `model.rs` (qty, bid area, origin, no marks, no conditions, vars Q, units LS EA CY m³ …, estimate row at its quantity with origin; guards and area cleanup); 3 tests pass and the full cc-takeoff suite is green. `fixedqty`/tag-schedule imports and bid leveling build on it next.
- 2026-12-14 FP14.takeoffcraft.11: TakeoffCraft's shared length arithmetic (0.6 DF.3) — `lencalc.rs` (calc over the tokenizer that keeps a length's own marks, the function table, unit powers, depth/length limits, the name lookup, names_in, has_arithmetic); 3 tests pinned against the JS module run under node pass. Using it in the typed-length entries is open.
- 2026-12-14 FP14.takeoffcraft.10: TakeoffCraft 0.8's carbon calculation and 5D price table — `carbon.rs` (read/write the carbon part, basis_of/in_basis with wall area and density, calc_carbon lines/left/total/unchecked, carbon_csv, price_rows, price_table_json/csv); 3 tests pinned against the JS module run under node pass. The panel is open.
- 2026-12-14 FP14.takeoffcraft.9: TakeoffCraft 0.8's carbon factor table — `carbon_factors.rs` (19 starter rows, clean_row codes, merge_table, JSON/CSV round trips with guarded cells, match_row with classes and word plurals, norm); 3 tests pinned against the JS module run under node pass. carbon.rs (the calculation) and the panel are open.
- 2026-12-14 FP14.takeoffcraft.8: TakeoffCraft's quantity changes in a CSV and worksheet rows — qchanges `changes_csv`/`changes_rows` (word table with overrides, currency head, item rows, foot with net change/counts/totals, CSV cell guard, worksheet cell styles); 3 qchanges tests pass. changesPdf and the panel are open.
- 2026-12-14 FP14.takeoffcraft.7: TakeoffCraft MW.354 quantity changes, the model — `qchanges.rs` (snapshot_of, diff with key/name matching, new/gone/changed/same, money and percents, totals and byUnit, clean_qchg); 2 tests pinned against the JS module run under node pass. The CSV/worksheet/PDF writers and the panel are open.
- 2026-12-14 FP14.takeoffcraft.6: TakeoffCraft 0.14.0's supplier check — `supply.rs` check (statuses short/late/unknown/unit, unmatched, critical), problems_of (supply.short / supply.lead / backorder), library_prices (prices into the Library with skipped reasons); 2 more tests pinned against the JS module run under node pass. The Supply panel and order list are open.
- 2026-12-14 FP14.takeoffcraft.5: TakeoffCraft 0.14.0's supplier stock files, in part — `supply.rs` (parse_stock/parse_lead, read_supply_csv/rows, the project-file store and add_source, needs_of); 3 tests pinned against the JS module run under node pass. check/problems/library_prices and the Supply panel are open.
- 2026-12-14 FP14.takeoffcraft.4: TakeoffCraft 0.14.0's price memory — `prices.rs` (keyOf, store read/write, used_priced, record_job, stats, find, plan with skipped units, forget/clear/count); 3 tests pinned against the JS module run under node. The Prices panel and learn-from-a-past-takeoff are open.
- 2026-12-14 FP14.takeoffcraft.3: TakeoffCraft 0.14.0's pick-linework path measure — `pickpath.rs` (candidate paths, chain_from with gaps/junctions, loops_around, trim_last, points/length/area, step_gap) on the existing SnapIndex; 2 tests ported from the JS section pass. The pick tool and the rest of CAD takeoff are open.
- 2026-12-14 FP14.takeoffcraft.2: TakeoffCraft 0.14.0's ten arc methods — `arcs.rs` (the shared solver: eleven methods, pointer values, drag, sweep, three points, end tangent) and `arcmethods.rs` (asks/next_role, finish, preview, click_value, typed_value, handedness); 4 tests ported from the JS test pass. The tool and its Arc method box are open.
- 2026-12-14 FP14.takeoffcraft.1: TakeoffCraft 0.14.0's page sizes — `pagesize.rs` (ISO 216 A/B, ISO 269 C, ANSI and ARCH tables, `page_size`, `size_text`, `group_by_size`) with 3 tests ported from the JS test; the Sheets list's size line and "By size" grouping in takeoff mode; the 0.14.0 catalog overlays (1,532 English, 1,441 es-MX keys). Open: Properties/Pages labels, workbook/report columns.
- 2026-12-14 FP14.bimcraft.1–57: BimCraft's 0.14.0 JavaScript forward-port began (`docs/forward-port-bimcraft-0.14.md`):
  the shared units table and preferences, the number-by-rule engine, snap core and the project-level undo reporter, the
  Studio Live presence/follow/class-room pure helpers, the curtains-and-blinds model, the snap feature points, the
  daylight-factor core, the daylight sky/VSC maths and the energy loads/envelope helpers are ported to `cc-bim` with 90
  new test functions (131 `cc-bim --lib` tests green) and their `nr.*`/`snap.*`/`live.*`/`cur.*`/`day.*`/`energy.*` catalog
  keys (en + es-MX); the full 0.14.0 catalog overlay (all 16,170 missing keys, en + es-MX), all 231 English help
  topics, the MEP pipe-specs engine/data and the MEP duct-sizing math, fixtures/inline components, network graph, cable carriers steel spools and the solar sun/PV string maths the development appraisal engine and ASCE 7 loads/combos plus display-unit/number-rule/curtains wiring helpers and electrical wire sizing and MEP flow analysis plus climate scenarios, electrical room loads and carbon factor table/engine plus carbon model core, daylight results/CSV and MEP connection helpers and the carbon IFC reader/writer and carbon model wrapper and energy U-values read/write and electrical device reads and daylight geometry primitives and gatherRooms and gatherEnergy walks and the energy setup/command half plus daylight/carbon panel commands and the MEP equipment catalog/build OEM families and their model read/write added. The rest of the 17.3 MB / 157-topic delta (MEP, energy/climate,
  structure, architecture, documentation, scans, USD, UI) stays open and listed in the plan and `docs/gaps.md`.
- 2026-12-14 FP14.bimcraft.56: MEP network router (`cc_bim::mep_route_network`; routeNetwork, tee placement, main pieces/flows, branches, sliceLine/selfOverlaps); cc-bim --lib 133 tests green.
- 2026-12-17 FP14.bimcraft.57: MEP reroute planner (`cc_bim::mep_reroute`; networkOf/openEnds, planReroute variants, fixed ends/sizes/items/drop, layout callback); cc-bim --lib 136 tests green.
- 2026-12-21 FP14.civilcraft.136: C12 underground utility networks (OSM) — new utilnet::services / layer_defs / clean_utilities / diameter_mm / from_overpass / crossings / crossings_along / trench / scene_items / ifc_model; 1 more test.
- 2026-12-21 FP14.civilcraft.137: C12 water mains as drawn things — new water_objects::clean_fittings / layout / schedule / schedule_csv / scene_items / water_network / water_from_network; 1 more test.
- 2026-12-21 FP14.civilcraft.138: C12 water mains solver — new water::defaults / empty_water / clean_water / pump_curve / hw_loss / solve (dense Cholesky and Jacobi PCG); 1 more test.
- 2026-12-21 FP14.civilcraft.139: C12 water mains fire flow / extended period / EPANET text — water::fire_flow / extended / write_inp / read_inp; 1 more test.
- 2026-12-21 FP14.civilcraft.140: C12 make it rain grid and depressions — new rain::Dem / dem_from_grid / dem_from_surface / paint / cell_at / find_depressions / rain_at / hyeto_depth / alternating_block; 1 more test.
- 2026-12-21 FP14.civilcraft.141: C12 make it rain simulation — rain::RainSim (new / step / advance / run / result) + run_sliced; 1 more test.
- 2026-12-21 FP14.civilcraft.135: C12 storm-drain inlets — new inlet::gutter_flow / gutter / frontal_flow / inlet_on_grade / inlet_in_sag / run_inlet / bypass_loop / clean_inlet; 1 more test.
- 2026-12-21 FP14.civilcraft.134: C12 sanitary sewer design — new sewer::sewer_defaults / clean_sewer / clean_sew_load / peaking_factor / flow_text / sewer_flows / size_sewers; 1 more test.
- 2026-12-20 FP14.civilcraft.133: C11 swept envelope and dense grid — swept::swept_envelope / envelope / envelope_grid (trace_loops, simplify); 1 more test.
- 2026-12-20 FP14.civilcraft.132: C11 swept path plan items — swept::swept_items (loops, outer wheel paths thinned, the name); 1 more test.
- 2026-12-20 FP14.civilcraft.131: C11 swept paths (part 1) — new swept::vehicles / clean_vehicle / steady_radii / clean_swept / alignment_path / simulate / body_outline; featureline::point_on_seg; 8 more tests.
- 2026-12-20 FP14.civilcraft.130: C10 railway turnouts placed on an alignment — new rail_turnouts::place_turnout / place_all / turnout_checks / turnout_scene_items / turnout_lines_3d; 1 more test.
- 2026-12-20 FP14.civilcraft.129: C10 railway clearance sweep, check and plan items — rail_clearance::sweep / check / clearance_scene_items / other_track_obstacles (RailAlign closures); 1 more test.
- 2026-12-20 FP14.civilcraft.128: C10 turnout geometry — new turnout::frog_angle / frog_number / turnout / crossover / diverging_speed / curve_allowance / envelope_at / pip / seg_x / overlap / clashes / min_spacing; 1 more test.
- 2026-12-20 FP14.civilcraft.127: C10 railway track geometry checks — rail_checks::check_limits / curvature_at / track_checks (horizontal radius / arc / straight, cant deficiency rate, grades, vertical curves, the Problems warnings); 3 more tests.
- 2026-12-20 FP14.civilcraft.126: C10 railway cant plan and the cant at a station — alignment::Pi tr / cant + Alignment::curves() (CurveRec), rail::cant_plan / cant_at (ramps, segments, warnings, heights, pivots); 4 more tests.
- 2026-12-20 FP14.civilcraft.125: C10 railway track section, quantities and plan items — rail::track_shape / track_quantities / rail_scene_items; 1 more test.
- 2026-12-20 FP14.civilcraft.124: C10 railway settings, standards and clearance envelope — rail_standard / rail_clearance / rail (pure parts); 1 more test.
- 2026-12-20 FP14.civilcraft.123: C7 point table freeze / thaw — PointTable::freeze / thaw (snapshot tokens); 1 more test.
- 2026-12-20 FP14.civilcraft.122: C7 point table Worker blocks — point_table::Block / Parts / BlockWriter / point_blocks / PointTable::from_parts; 1 more test.
- 2026-12-20 FP14.civilcraft.121: C7 compressed LAZ fixture test — io_civil cloud_laz.rs builds a LAZ with laz-rs; las_info + load_cloud_any decode it; 1 more test.
- 2026-12-20 FP14.civilcraft.120: C7 E57 cloud load — io_civil::cloud_e57::load_e57 (decode_e57_native → Keeper / Bounds / notes / CRS / finish), load_cloud_any e57 dispatch; 1 more test.
- 2026-12-20 FP14.civilcraft.119: C7 LAS / LAZ cloud info and load — io_civil::cloud_las::las_info / scan_las / load_cloud_any over io_civil::las; 1 more test.
- 2026-12-20 FP14.civilcraft.118: C7 PTX scan and the cloud load — pointcloud_scan::scan_ptx, pointcloud_load::load_cloud (budget clamp, dispatch, finish); 1 more test.
- 2026-12-20 FP14.civilcraft.117: C7 PLY and PCD scan loaders — pointcloud_scan::scan_ply / scan_pcd; pointcloud.rs split into core / info / load / scan with re-exports; 1 more test.
- 2026-12-20 FP14.civilcraft.116: C7 point cloud loading core — pointcloud::Keeper / Bounds / clamp16 / intensities / ptx_info / scan_text / CloudRead / finish; 1 more test.
- 2026-12-20 FP14.civilcraft.115: C7 point cloud header parsers — pointcloud::text_info / ply_info / pcd_info (textInfo / plyInfo / pcdInfo), plain_info, us_num; 1 more test.
- 2026-12-20 FP14.civilcraft.114: C7 E57 scans — e57::parse_xml / e57_contents / e57_detail / decode_e57_native (paged file, data packets, bit-packed codecs, poses, pictures); 1 more test.
- 2026-12-20 FP14.civilcraft.113: C7 point table and visible groups — point_table::PointTable (views / rows / block JSON and pretty / edits), point_groups::visible_table; 1 more test.
- 2026-12-20 FP14.civilcraft.112: C7 create points from survey arithmetic — point_create::polar / turned / bearing_bearing / distance_distance / bearing_distance / slope_z / station_offset_point / at_interval / between / number_for / add_points; es-MX cp keys; 1 more test.
- 2026-12-20 FP14.civilcraft.111: C7 point cloud model and colouring — pointcloud::sniff_cloud / native_card / text_columns / Cloud / colorize / color_modes / slice_of / point_at / nearest_on_screen / cloud_summary; 1 more test.
- 2026-12-20 FP14.civilcraft.110: C7 design points — design_points::design_blk / is_design / source_of / clean_range / next_number / check_design_point / add_design_point / design_points / set_source; 1 more test.
- 2026-12-20 FP14.civilcraft.109: C7 point group editing and reports — point_groups::add_group / update_group / rename_group / delete_group / bulk_edit / report_rows / report_csv / pnezd_csv; shared write_points 0.14 rules; 1 more test.
- 2026-12-20 FP14.civilcraft.108: C7 point groups model — point_groups::parse_ranges / ranges_text / clean_rules / clean_group / clean_groups / has_rules / matcher / members / group_count; 1 more test.
- 2026-12-20 FP14.civilcraft.107: C7 point cloud file types — cloud_types::CLOUD_READ / cloud_native / cloud_accept / cloud_signature / native_cloud / is_cloud_file; 1 more test.
- 2026-12-20 FP14.civilcraft.106: C6 parking record cleaners — parking_apply::MAX_LOTS / clean_opts / clean_parking; 1 more test.
- 2026-12-20 FP14.civilcraft.105: C6 parking scene items and schedule — parking::layer_defs / scene_items / schedule_rows / schedule_csv; 1 more test.
- 2026-12-20 FP14.civilcraft.104: C6 parking drains and dish grading — parking::pick_drains / dish_grade; 1 more test.
- 2026-12-20 FP14.civilcraft.103: C6 parking layout — parking::layout (bands, islands, accessible, checks); 1 more test.
- 2026-12-20 FP14.civilcraft.102: C6 parking defaults and accessible counts — parking::tables / region_of / defaults / accessible_count / van_count / poly_area; 1 more test.
- 2026-12-20 FP14.civilcraft.101: C6 parking regional tables — parking_regions::regions / ids / cited_for / for_units; 1 more test.
- 2026-12-20 FP14.civilcraft.100: C3 PV string design — pv_string::voc_at / vmp_at / string_window / design_strings; 1 more test.
- 2026-12-20 FP14.civilcraft.99: C3 named time zones for the sun hours — cc_clock::zone_offset_seconds, sunhours::utc_offset_for named zones; 1 more test.
- 2026-12-20 FP14.civilcraft.98: C3 PV array on the project — solar_run::ground_of / site_of / plan_array, io_civil::solar_run::crs_site; 3 tests.
- 2026-12-20 FP14.civilcraft.97: C3 PV ground yield — solar::yield_ground (self-shading, horizon, yield_of); 1 more test.
- 2026-12-20 FP14.civilcraft.96: C3 PV shadows — pv_shade::obstructions / table_tris / blocked / sample_points / shade_grid / beam_loss; 1 more test.
- 2026-12-20 FP14.civilcraft.95: C3 PV year energy — pv_yield::losses_of / cell_temperature / module_dc / sky_year / sun_grid_of / yield_of; 1 more test.
- 2026-12-20 FP14.civilcraft.94: C3 PV sun, sky and hour light — pv::sun_at / clear_sky / day_irradiance / poa; 1 more test.
- 2026-12-20 FP14.civilcraft.93: C3 PV horizon profile and table rows — solar::horizon_profile / table_rows; 1 more test.
- 2026-12-20 FP14.civilcraft.92: C3 PV ground planner and table modules — solar::plan_ground / module_geometry; 1 more test.
- 2026-12-20 FP14.civilcraft.91: C3 PV winter pitch and ground rows — pv::pv_sun_position / solar_to_clock / winter_pitch / ground_layout; 1 more test.
- 2026-12-20 FP14.civilcraft.90: C3 PV roof module packing — pv::fit_face / in_union; 1 more test.
- 2026-12-20 FP14.civilcraft.89: C3 PV roof faces — pv::roof_faces (face clustering, normal / basis / tilt / azimuth / area / centroid); 1 more test.
- 2026-12-20 FP14.civilcraft.88: C3 solar-run helpers — solar::region_of / keep_outs_of / summary_of; 1 more test.
- 2026-12-20 FP14.civilcraft.87: C3 solar array project state — solar::clean_solar_array / clean_solar; 1 more test.
- 2026-12-20 FP14.civilcraft.86: C3 PV module CSV and array kWp — pv::modules_csv / parse_modules_csv / array_kwp; 1 more test.
- 2026-12-20 FP14.civilcraft.85: C3 PV site frame and plane geometry — pv::frame_of / bearing / plane_normal / tilt_azimuth_of / basis_of / basis_of_normal; 1 more test.
- 2026-12-20 FP14.civilcraft.84: C3 PV inverter and module list — pv::starter_inverter / clean_modules; 1 more test.
- 2026-12-20 FP14.civilcraft.83: C3 PV module table — cc_civil::pv starter_module / clean_module; 1 test.
- 2026-12-20 FP14.civilcraft.82: C3 solar array options model — cc_civil::solar defaults / clean_options (the 15 PV options); 1 test.
- 2026-12-20 FP14.civilcraft.81: C3 sun-hours worker split — run_sun_hours (round-robin day chunks, sun_hours per chunk, merge_results); 1 more test.
- 2026-12-20 FP14.civilcraft.80: C3 sun-hours analysis — sun_hours (ground grid, masked cells, wall points, day loop, means), merge_results, facade_summary, facade_csv, ground_csv; 1 more test.
- 2026-12-20 FP14.civilcraft.79: C3 sun hours core — utc_offset_for (typed), sun_samples, terrain_raster / sample_raster, make_world, is_lit (prism crossings + terrain march); 4 tests.
- 2026-12-20 FP14.civilcraft.78: target picking — target_lines::seg_dist and target_near (nearest feature / alignment / offset line within the tolerance, kinds filter); 2 tests.
- 2026-12-20 FP14.civilcraft.77: the corridor pavement courses — CP part / layers, info.courses (inner / outer edges per section), course_quantities (area / volume / length); 1 test.
- 2026-12-20 FP14.civilcraft.76: the corridor WL.25 targets and target lines — target_lines (seg_of / alignment_line / offset_line / target_ids), Assembly.targets, project line resolution (feature / alignment / offset, use u.lines), corridor_patch target counts, simple / parts / template target hooks, info.targets; 4 tests.
- 2026-12-20 FP14.civilcraft.75: the corridor parts path — Assembly parts (clean_sides), nc_of / lane_run_width in the super plan and section slopes, walk_side (parts, curb, codes, daylight, noEnd), per-code lines; 3 tests.
- 2026-12-20 FP14.civilcraft.74: the corridor parts and targets model — new cc_civil::corridor_parts (default_part, preset_parts, clean_layers / default_layer, clean_parts / clean_sides, nc_of, lane_run_width, clean_targets, section_hit); 2 node-oracle tests.
- 2026-12-20 FP14.civilcraft.73: the corridor named values and assembly noEnd wired into the sweep — read_assembly named/noEnd/units, namedAt over the use params, row-end sections, the simple path edge DL and the region side noEnd edge point; 2 tests.
- 2026-12-20 FP14.civilcraft.72: the template binding check and named values — binding_check (the draft's bound params and problems), clean_named / named_value_at / named_at (ramp / hold / point rows, untrusted cleaning); 2 node-oracle tests.
- 2026-12-20 FP14.civilcraft.71: the best-route window and command — civil.route / civil.route.csv, the eg71 prefs, the eg-route tool, the window over the .70 model; 4 UI command tests; UI check pending (not built on this host).
- 2026-12-17 FP14.civilcraft.70: the best-route dialog model — eg-ui route window state / options / run result (status, summary, points, profile, CSV), alignment PIs, tool ends; 3 tests; the window over it remains open (landed in .71); UI check crashed (rustc SIGSEGV), pending.
- 2026-12-20 FP14.bimcraft.58: steel stair build (`cc_bim::steel_stair`; parts/welds/flights/landings/rails/steps, stringer end cuts and post base plates, cut list/CSV, tread detail, BIM element); cc-bim --lib 139 tests green.
- 2026-12-20 FP14.bimcraft.59: MEP run model read/write (`cc_bim::mep_model`; readRuns/writeDef/relabel/setRunIn, sectionOf, inlineFits, okEnds/okInstruments/okPoints, runDefaults/drainMinimum, syncMepData); cc-bim --lib 142 tests green.
- 2026-12-20 FP14.bimcraft.60: MEP run layout engine (`cc_bim::mep_layout`; mepLayout segments/elbows/tees/wyes/reducers/valves with ports, runVertices, bendR, refusals with detail); cc-bim --lib 144 tests green.
- 2026-12-20 FP14.bimcraft.61: MEP pipe-spec and family use/save in the model (`cc_bim::pipe_specs_model`; specUse/familyUse, saveSpecs/saveFamily/removeFamily with in-use refusals and project psets); cc-bim --lib 146 tests green.
- 2026-12-20 FP14.bimcraft.62: MEP against the structure (`cc_bim::mep_structure`; clash sets, soft clearances, openings, CSV and BCF topics); cc-bim --lib 147 tests green.
- 2026-12-20 FP14.bimcraft.63: MEP run part writer geometry and types (`cc_bim::mep_write`; profileFor, outlinePts, bodyOf, inlineBody, loft, typeOf, specSegmentType, inlineDef, portsOfParts); cc-bim --lib 148 tests green.
- 2026-12-20 FP14.bimcraft.64: MEP run part writer (`cc_bim::mep_write::write_part`; element lines, placement, Body/Axis reps, styles, types, materials, psets, QTO, ports/nests); cc-bim --lib 149 tests green.
- 2026-12-20 FP14.bimcraft.65: MEP port plumbing and run along (`cc_bim::mep_write`; connectedPorts, portAt/portOwner, placeIn, readFixturePorts, linkTouching, joinPorts, connectPorts, along/runLength); cc-bim --lib 150 tests green.
- 2026-12-20 FP14.bimcraft.66: MEP planning, fingerprint and writeChanged (`cc_bim::mep_write`; planLayout, refuseLayout, fingerprint, writeChanged with spool psets and systems); cc-bim --lib 151 tests green.
- 2026-12-20 FP14.bimcraft.67: MEP regenMep (`cc_bim::mep_write`; equipment-fixed ends, follow/reroute, open-end notes, makeRunElement); cc-bim --lib 152 tests green.
- 2026-12-20 FP14.bimcraft.68: MEP run operations (`cc_bim::mep_write`; placeRunIn, changeRun, removeRuns, addValve/setRegulatorKpa/removeValve/replaceValve); cc-bim --lib 153 tests green.
- 2026-12-20 FP14.bimcraft.69: MEP run schedules (`cc_bim::mep_write::run_schedules`; pipe/duct/fitting rows, pipeSize records, lengths and duct areas); cc-bim --lib 154 tests green.
- 2026-12-20 FP14.bimcraft.70: MEP drainage and slope modules (`cc_bim::mep_drainage`, `cc_bim::mep_slope`; capacity/smallestSize/drainNetwork/upstreamFirst, slope helpers and reslope); cc-bim --lib 156 tests green.
- 2026-12-20 FP14.bimcraft.71: MEP drain plan, sizeDrains, planReslope and reslopeDrains (`cc_bim::mep_write`); cc-bim --lib 157 tests green.
- 2026-12-20 FP14.bimcraft.72: MEP Connections check with the run side (`cc_bim::mep_check::check_connections`); cc-bim --lib 158 tests green.
- 2026-12-20 FP14.bimcraft.73: Fuel-gas pipe sizing (`cc_bim::mep_gas`; equations, presets, sizeGas zones/proposals); cc-bim --lib 159 tests green.
- 2026-12-20 FP14.bimcraft.74: Flexible-duct limit, plumbing standard and loose fittings (`cc_bim::mep_flex`, `mep_standard`, `mep_loose`; flex-long and loose wired into `mep_check`); cc-bim --lib 163 tests green.
- 2026-12-20 FP14.bimcraft.75: Spool sheets as PDF and CSV (`cc_bim::mep_spool_sheet`; spoolPdf, spoolCsvRows); cc-bim --lib 164 tests green.
- 2026-12-20 FP14.bimcraft.76: Spool sheets of the model (`cc_bim::mep_spools::spool_sheet`, `sheets_for`); cc-bim --lib 165 tests green.
- 2026-12-20 FP14.bimcraft.77: Photometry (IES/EULUMDAT parsing, candela, grid, checks, CSV/heat map) and `duct_cut_list_of`; cc-bim --lib 167 tests green.
- 2026-12-20 FP14.bimcraft.78: Shared PCF interop in the new `lib/interop` crate `cc-interop` (read_pcf, write_pcf, connect, length_of, fmt); cc-interop --lib 1 test green, cc-bim --lib 167 green.
- 2026-12-20 FP14.bimcraft.79: PCF in and out of the pipe runs (`cc_bim::mep_pcf`: export_pcf, import_pcf, dn_of_nps, nps_of_dn) over cc-interop; cc-bim --lib 168 tests green.
- 2026-12-20 FP14.bimcraft.80: Calc units and the MEP results as Problems (`cc_bim::mep_calc_units`, `cc_bim::mep_problems`); cc-bim --lib 170 tests green.
- 2026-12-20 FP14.bimcraft.81: Cable fills by carrier run (`mep_carrier::fill_by_run`) and `carrier_problems`; cc-bim --lib 171 tests green.
- 2026-12-20 FP14.bimcraft.82: HVAC line sets, capacities and routing (`cc_bim::mep_hvac`); cc-bim --lib 172 tests green.
- 2026-12-20 FP14.bimcraft.83: HVAC equipment pack (seven kinds in `cc_bim::mep_equipment`); cc-bim --lib 173 tests green.
- 2026-12-20 FP14.bimcraft.84: Plant pack (chillers and heat pump, flows/waterSize/clearances/plantSets, pack psets wired); cc-bim --lib 175 tests green.
- 2026-12-20 FP14.bimcraft.85: Line-set planning between two placed pieces (`cc_bim::mep_hvac::plan_line_set`); cc-bim --lib 176 tests green.
- 2026-12-20 FP14.bimcraft.86: UFH loops reading half (mep_ufh_model) and the `ufh-loose` check in mep_check; cc-bim --lib 178 tests green.
- 2026-12-20 FP14.bimcraft.87: UFH geometry core (`cc_bim::mep_ufh_geom`: areas, bends/fillet, path clash); cc-bim --lib 179 tests green.
- 2026-12-20 FP14.bimcraft.88: UFH planner (`cc_bim::mep_ufh_geom::plan_ufh`); cc-bim --lib 180 tests green.
- 2026-12-20 FP14.bimcraft.89: gravity drainage (`cc_bim::mep_route_gravity`: `plan_drainage`, `gravity_tree`), Node-oracle compared; cc-bim --lib 181 tests green.
- 2026-12-20 FP14.bimcraft.90: domestic water supply (`cc_bim::mep_route_water`: `plan_water`, `boxes_of_runs`, `hot_from`), Node-oracle compared; cc-bim --lib 182 tests green.
- 2026-12-20 FP14.bimcraft.91: refrigerant lines (`cc_bim::mep_route_refrigerant`: `plan_refrigerant`, `offset_path`, `lateral0`, `port_lateral`), Node-oracle compared; cc-bim --lib 183 tests green.
- 2026-12-20 FP14.bimcraft.92: route systems adapter (`cc_bim::mep_route_systems`: `plan_drain`, `plan_water_systems`, `plan_refrigerant`); cc-bim --lib 184 tests green.
- 2026-12-20 FP14.bimcraft.93: fee against time (`cc_bim::fee_time`, `app/fee-time.js`, over `cc-clock`); cc-bim --lib 185 tests green.
- 2026-12-20 FP14.bimcraft.94: heating manifold zone (`cc_bim::mep_manifold`: `plan_manifold`, `radiators_for`, `generators_for`); cc-bim --lib 186 tests green.
- 2026-12-21 FP14.bimcraft.95: 3D MEP router adapter (`cc_bim::mep_autoroute`: `plan_ducts`, `obstacles_from`, `to_plan_of`, `loads_of`; duct network vs Node oracle); cc-bim --lib 187 tests green.
- 2026-12-21 FP14.bimcraft.96: build 3D from a CadCraft MEP drawing (`cc_bim::mep_from2d`: `plan_from2d`, `record_of`, `entities_from_json`, the 2D equip/port/symbol tables), Node-oracle compared; cc-bim --lib 188 tests green.
- 2026-12-21 FP14.bimcraft.97: PV array yearly yield (`cc_bim::pv_yield`: `yield_of`, `cell_temperature`, `module_dc`, `sky_year`), Node-oracle compared; cc-bim --lib 189 tests green.
- 2026-12-21 FP14.bimcraft.98: PV array shading (`cc_bim::pv_shade`: `shade_grid`, `blocked`, `sample_points`, `beam_loss`, `obstructions`), Node-oracle compared; cc-bim --lib 190 tests green.
- 2026-12-21 FP14.bimcraft.99: fire weather index (`cc_bim::climate_fwi`: `fwi_day`, `fwi_series`, the Canadian FWI system), Node-oracle compared; cc-bim --lib 191 tests green.
- 2026-12-21 FP14.bimcraft.100: future climate EPW morphing (`cc_bim::climate_morph`: `morph_epw`, `epw_columns`, `monthly_stats`, `dew_point`), Node-oracle compared; cc-bim --lib 192 tests green.
- 2026-12-21 FP14.bimcraft.101: future-climate data pack (`cc_bim::climate_pack`: `read_pack_json`, `read_pack_str`, `future_at`, `nearest`, `distance_km`), Node-oracle compared; cc-bim --lib 193 tests green.
- 2026-12-21 FP14.bimcraft.102: ASCE 7 design response spectrum (`cc_bim::frame_spectrum`: `design_spectrum`, `spectrum_points`), Node-oracle compared; cc-bim --lib 194 tests green.
- 2026-12-21 FP14.bimcraft.103: beams cut back at columns (`cc_bim::beam_cuts`: `column_span`, `beam_pieces`, `near_miss`), Node-oracle compared; cc-bim --lib 195 tests green.
- 2026-12-21 FP14.bimcraft.104: frame analysis charts (`cc_bim::frame_chart`: `line_chart`, `bar_chart`, `thin`), Node-oracle compared; cc-bim --lib 196 tests green.
- 2026-12-20 FP14.bimcraft.201: Guide lines (`cc_bim::arch_guides`: cleanGuides, line maths, clip/snap, view/plane guides, style, grips); cc-bim --lib 170 tests green.
- 2026-12-20 FP14.bimcraft.202: Room acoustics by octave band (`cc_bim::ctx_acoustics`: air absorption, materials/furnishings, reverb, rtProblems); cc-bim --lib 172 tests green.
- 2026-12-20 FP14.bimcraft.203: Planting placement (`cc_bim::arch_planting`: mulberry32, plantArea, plantLine, countBy); cc-bim --lib 174 tests green.
- 2026-12-20 FP14.bimcraft.204: Rooms and building outline geometry (`cc_bim::arch_rooms`: planLoops, loopAt, ceilingLoop, area/perim/centroid/labelPoint); cc-bim --lib 176 tests green.
- 2026-12-20 FP14.bimcraft.205: Floor by outline from picked walls (`cc_bim::arch_floor_outline`: resolveFace/wallEdge/joinEdges/outlineOf/checkOutline); cc-bim --lib 178 tests green.
- 2026-12-20 FP14.bimcraft.206: Permit package (`cc_bim::doc_permit_package`: review/problem comments, markdown cover, CSV, packageEntries/Files); cc-bim --lib 180 tests green.
- 2026-12-20 FP14.bimcraft.207: Trim profiles (`cc_bim::arch_profiles`: flattenLoop, validate/clean profiles, starters, bounds/area, triangulate, profileText/FromText); cc-bim --lib 182 tests green.
- 2026-12-20 FP14.bimcraft.208: Floor falls to drains (`cc_bim::arch_floor_falls`: cleanFalls/onFloor/nearest/heightAt, plan mesh and fallsMesh with ridges, arrows and stats, parseFall/ratioText/percentText); cc-bim --lib 184 tests green.
- 2026-12-20 FP14.bimcraft.209: Sweeps along paths (`cc_bim::arch_sweeps`: wallFace, chainSegments, loopRun, gapsFor, cutRun, sweepMesh, planOutlines); cc-bim --lib 186 tests green.
- 2026-12-20 FP14.bimcraft.210: Computed room impulse response and listening (`cc_bim::ctx_acoustics_ir`: fft, bandFilter, synthIR, measureRT, drySample, convolve/listen, wavBytes); cc-bim --lib 188 tests green.
- 2026-12-20 FP14.bimcraft.211: Markdown blocks and Word documents (`cc_bim::doc_docx`: inline/parseMarkdown, docDocx parts and zip); cc-bim --lib 190 tests green.
- 2026-12-20 FP14.bimcraft.212: Trade document templates and field registry (`cc_bim::doc_templates`: template tags, seven templates, missingTags, DocFields registry/figures, mdEscape/mdTable); cc-bim --lib 192 tests green.
- 2026-12-20 FP14.bimcraft.213: Guides on the project (`cc_bim::guides_model`: read_guide_set/read_guides, save_guides with guides.err.* refusals, CadCraft_Guides pset); cc-bim --lib 194 tests green.
- 2026-12-20 FP14.bimcraft.214: Furnish rooms (`cc_bim::ctx_furnish`: pieces/presets, plan_furnish, furnish_problems, footprint/overlap/edge/zone helpers); cc-bim --lib 196 tests green.
- 2026-12-20 FP14.bimcraft.215: Furniture fit check (`cc_bim::ctx_fit_check`: check_fit/checkFit rows, way check, passes_door, will_it_fit, fit_problems); cc-bim --lib 198 tests green.
- 2026-12-20 FP14.bimcraft.216: Point-cloud crop box (`cc_bim::ctx_cloud_crop`: normalizeCrop/keeps, box/model matrices, union/fit bounds, moveFace, encode/decode); cc-bim --lib 199 tests green.
- 2026-12-20 FP14.bimcraft.217: Point-cloud plan slice, snapping grid and square-up (`cc_bim::ctx_cloud_slice`: plan_matrix, slice_points, SliceGrid, square_angle, floor_z, transforms); cc-bim --lib 201 tests green.
- 2026-12-20 FP14.bimcraft.218: Curtain system cut by the roof line (`cc_bim::arch_curtain_roof_cut`: top_line, cut_curtain, sliver join, heads/horizontals/uprights); cc-bim --lib 203 tests green.
- 2026-12-20 FP14.bimcraft.219: Sheet marks (`cc_bim::doc_sheet_marks`: revision clouds/arcs/items, revision rows/table, scale bar, north mark, hull, key plan); cc-bim --lib 205 tests green.
- 2026-12-20 FP14.bimcraft.220: Query language and evaluator (`cc_bim::doc_query`: parser/describe, kinds, resolver, joins/conditions, aggregates/grouping/ordering, CSV, completions, reports); cc-bim --lib 207 tests green.
- 2026-12-20 FP14.bimcraft.221: Sheet keynotes, standard notes and saved view positions (`cc_bim::doc_keynotes`, `doc_sheet_notes`, `doc_sheet_positions`: keynote legend/text/wrap/items, notes clean/pick/height/items, positions clean/make/apply); cc-bim --lib 210 tests green.
- 2026-12-20 FP14.bimcraft.222: Plan symbol sets (`cc_bim::arch_symbol_sets`: readSet, registry/search, problems, bounds/plan/svg, favourites); cc-bim --lib 212 tests green.
- 2026-12-20 FP14.bimcraft.223: Collada 1.4.1 writer (`cc_bim::export_collada`: escaping, geometry/node/effects/materials, geo extra, document parts/text, KML); cc-bim --lib 213 tests green.
- 2026-12-20 FP14.bimcraft.224: Sheet sets, publish receipts and file names (`cc_bim::doc_sheet_sets`: sets/naming/receipts/advice, CadCraft_SheetSets pset read/save); cc-bim --lib 214 tests green.
- 2026-12-21 FP14.bimcraft.225: Issue fields, views and made issues (`cc_bim::doc_issue_fields`: lists/filters/edits, view add/remove/move, IDS and clash items, mergeMade); cc-bim --lib 216 tests green.
- 2026-12-21 FP14.bimcraft.226: View folders model (`cc_bim::doc_view_folders`: cleanFolders, folderTree, add/rename/delete/move, dropViewsIn/placeBesideIn, psets); cc-bim --lib 218 tests green.
- 2026-12-21 FP14.bimcraft.227: View browser schemes (`cc_bim::doc_view_schemes`: cleaning, ready-made, save/delete/setViewProps, passes/groupViews); cc-bim --lib 220 tests green.
- 2026-12-21 FP14.bimcraft.228: Shared issue history (`cc_bim::doc_issue_history`: revisions/prints/cleaning, packPrints/compare, planIssue/changesSince/records, changelog table/CSV/markdown, JSON/merge/fromSheetIssues); cc-bim --lib 221 tests green.
- 2026-12-21 FP14.bimcraft.229: Ready looks, colour schemes and view looks (`cc_bim::doc_view_looks`: kindOf/lookBy, schemes read/apply, fill, faces far-to-near, resolver, view keys/cleanSpec, CadCraft_ViewLooks psets); cc-bim --lib 223 tests green.
- 2026-12-21 FP14.bimcraft.230: Linked models and link looks (`cc_bim::model_links`: look cleaning/lookFor/pens/kindOfClass/paleMix, per-view `CadCraft_LinkLooks`, linked models IfcDocumentReference + `CadCraft_Links`, map/pairs/scene matrices); cc-bim --lib 225 tests green.
- 2026-12-21 FP14.bimcraft.231: Pin core and drawn floors read half (`cc_bim::pin_core`: pin kind/test/guard/who; `cc_bim::model_floors`: polyProblem, inside, readDrawnFloors with openings, area); cc-bim --lib 227 tests green.
- 2026-12-21 FP14.bimcraft.232: Floor finish with falls model half (`cc_bim::floor_falls_model`: readFalls, fallsOf, setFalls with covering/pset/QTO and refusals, rigidMap, syncFloorFalls); cc-bim --lib 229 tests green.
- 2026-12-21 FP14.bimcraft.233: People rooms and furnishing room rows (`cc_bim::people_model`: UNOCCUPIED, namedRooms, roomCounts; `cc_bim::furnish_model`: guessKind, levelRooms); cc-bim --lib 231 tests green.
- 2026-12-21 FP14.bimcraft.234: Acoustics rooms from the model (`cc_bim::acoustics_model`: furnishings, acousticsRooms room boxes, model finishes, openings, people/furniture sabins, reverb results); cc-bim --lib 232 tests green.
- 2026-12-17 FP14.civilcraft.70: the best-route dialog model — eg-ui route window state / options / run result (status, summary, points, profile, CSV), alignment PIs, tool ends; 3 tests; the window over it remains open; UI check crashed (rustc SIGSEGV), pending.
- 2026-12-15 FP14.civilcraft.69: the template manager window (civil.templates / civil.templates.save / Templates window over the file model; load/save/apply); UI check blocked by rustc SIGSEGV (pending).
- 2026-12-15 FP14.civilcraft.68: the template file applied to the project (project_templates_file, apply_templates_file: replace / append by id, one undo step, notes); 1 more test.
- 2026-12-15 FP14.civilcraft.67: the template file model — templatesFile / readTemplatesFile (format/version, clean + source file, notfile/newer/dropped notes); 2 tests.
- 2026-12-15 FP14.civilcraft.66: the corridor-objects panel (civil.corridor.panel + Corridors window over corridor_panel / corridor_target_options, On/Off, Move, Remove, Add); UI check compiled.
- 2026-12-15 FP14.civilcraft.65: the corridor panel data model (corridor_panel rows with order / loops, corridor_target_options); 1 test.
- 2026-12-15 FP14.civilcraft.64: recorded the pending host verification of the civil.corridor UI tests and fmt/UI checks (rustc 1.99 crashes); no source change.
- 2026-12-15 FP14.civilcraft.63: the civil.corridor command tests (each action, seq ids, nothing-changed errors); the UI test run blocked by rustc ICE/SIGSEGV.
- 2026-12-15 FP14.civilcraft.62: the corridor-object command (civil.corridor: add / remove / rename / on / range / move, one undo step) in the UI; UI check compiled.
- 2026-12-15 FP14.civilcraft.61: corridorEntries / corridorOrder — the on-corridor entries and the junction / target graded order with loop marks; 1 test.
- 2026-12-15 FP14.civilcraft.60: ref-bundle tests (the bundle, ground_sig, describe_ref, the reloaded geometry / ground, the missing / notref refusals, unitsAdopted, a lost ground); 2 tests.
- 2026-12-15 FP14.civilcraft.59: ref-bundle.js — empty_file, referenceWithBundle, reloadWithBundle, groundSig, describeRef; no new tests.
- 2026-12-15 FP14.civilcraft.58: the project-model wiring of the corridor objects — every on-corridor graded (main + cr<n>), replaceRefSurfaces; no new tests.
- 2026-12-15 FP14.civilcraft.57: the feature-template ctl (control on a feature line) and the script corridor.patch control env tests; 2 tests.
- 2026-12-15 FP14.civilcraft.56: the control env for the feature-template sweep and the script corridor ops (self and named-alignment sources).
- 2026-12-15 FP14.civilcraft.55: the offset-alignment remainder — polyline, toAlignment (exact line / concentric arc / chords), stationOffsetAt and the project install (offsetAlignment / offsetAlignments / offsetDeps); 2 tests.
- 2026-12-15 FP14.civilcraft.54: the project-level point-control test (own alignment, offset alignment source, super-elevation table; info.controls rows) and the project template injection into the corridor assembly; 3 tests.
- 2026-12-15 FP14.civilcraft.53: the corridor control wiring — Assembly pc + CtlEnv, compute_graded builds the env, walk_templates_side resolves ctl and calls eval_template with the real ControlHook, shared log and info.controls.
- 2026-12-15 FP14.civilcraft.52: the templates control hook (eval_template control parameter, the point ctl mark) and the use ctl in clean_use; 2 tests.
- 2026-12-15 FP14.civilcraft.51: C9 point-controls.js — the control / rate cleaners, the rate table, the sources (self / offset alignment / other alignment cut), resolveCtl, the evaluator for the alignment and super controls with its log and rows; 2 tests.
- 2026-12-15 FP14.civilcraft.50: C9 offset-alignment.js — the clean tables, the offset alignment built from a parent alignment / profile (pieces, exact Gauss lengths, chords, own stationing, elevations / slopes, key stations, profile samples / profile, facts); 4 tests.
- 2026-12-15 FP14.civilcraft.49: C9 groundOfProject — the source's existing ground and extra surfaces as TIN points / faces; 1 test.
- 2026-12-15 FP14.civilcraft.48: C9 junction-corner.js — the return defaults and untrusted returns / turns, the corner area, junctionCorners (fillet, kinds, clamping, angle), laneZ, the corner patch, widthAt and turnWidenings; 4 tests.
- 2026-12-15 FP14.civilcraft.47: C9 junction.js — nominal widths, seg crossing, tangent crossing, T / crossing junction search with mouths and ids, pad ends, body outline / lines, body and pad elevations; 4 tests.
- 2026-12-15 FP14.civilcraft.46: C9 corridor-objects.js — the corridor object view / add / remove / rename / range / relink, Merge and clip bookkeeping, referenced alignments (copy, read-only restore, reload, template bring-along, clean ref), bundle notes; 4 tests.
- 2026-12-15 FP14.civilcraft.45: C9 intersection.js — curb fillets and the 3-centre return, the intersection outline / area / curb, ISD, sight triangle, offset / slice / dash, striping, crosswalks, signs and road quantities; 5 tests from test-civilcraft-intersection.
- 2026-12-15 FP14.civilcraft.44: C9 route.js — the A* route across the terrain (grade / curve limits, forbid / avoid / prefer polygons, earthwork, stats / curves / profile), 7 tests from test-civilcraft-route.
- 2026-12-15 FP14.civilcraft.43: full GIS analysis sub-tabs (Buffer / Overlay / Join / Select / Measure) and the attribute table sort / filter / selection / cell keyboard focus and editor; UI check.
- 2026-12-15 FP14.civilcraft.42: GIS analysis selection overlay on the plan, virtualised attribute table grid (show_rows), layer SVG export (civil.gis.svgsave + Save SVG); map layers / GIS export dialog confirmed already ported; UI check.
- 2026-12-15 FP14.civilcraft.41: the full GIS symbology editor tab (method, classes, size, fill, legend, ramp strip, compiled-class preview, CVD simulation strip/swatches); map layers confirmed already ported in civilmaps.rs; UI check.
- 2026-12-15 FP14.civilcraft.40: GIS tools dialog (Analysis / Table / Symbology / Layers tabs) on the run tools; civil.gis.tools; UI check.
- 2026-12-15 FP14.civilcraft.39: GIS layer wrappers (add / remove / set / transform in gis_run, moveLayers via CRS frames), feature-panel tool buttons, civil.gis.move and civil.gis.csvsave; 1 test.
- 2026-12-15 FP14.civilcraft.38: C5 GIS on the project — gis-analysis-run / gis-table-run (new layer or table edit per undo step), layer symbology in gis_state + project file, ga.* / gs.* / gt.* script ops, civil.gis.analysis / civil.gis.table commands; 3 tests.
- 2026-12-15 FP14.civilcraft.37: C5 GIS — gis-analysis.js, gis-symbology.js and gis-table.js: geometry / measure / statistics / query language / buffers / overlay / dissolve / spatial join; class breaks, ramps and colour-blind simulation, compile and clean symbology; table coerce, sort, filter, fields, calculator and CSV; 4 tests from the GIS analysis / table tests.
- 2026-12-15 FP14.civilcraft.36: contour smoothing in the display (`contour-smooth.js`): `display.smooth` light / strong applied by project.contours / contours_fg, saved only when on and cleaned from files, `civil.display smooth=`, Display panel select; 1 test.
- 2026-12-15 FP14.civilcraft.35: the model cut and terrain templates (`model-cut.js` rest): `sectionBands`, `modelCut` (pads, daylights, pipes, structures, features, alignments, parcels, masses), `modelCutSvg`, `terrainQuantities`, project `terrainTemplates` / `terrainResults` / region clips / `materials` terrain rows, sample-line section bands / layer lines / bottom-surface fill; 2 tests from test-civilcraft-modelcut.
- 2026-12-15 FP14.civilcraft.34: feature templates and corridor templates (`templates.js`, `feature-templates.js`): the template model / evaluation / examples / regions, feature line arcs (`bulges`), the corridor sweep (`walkTemplates` with regions, the end condition, slivers, components), the station grid (line stroke, corners, arc ends, 4000 cap), `featureTemplates` in the project file and as grading items `ftemplate`, `materials`, group template lines; 4 tests from the templates / ftstations JS tests.
- 2026-12-15 FP14.civilcraft.33: the sides and retaining walls in the window (`sides-ui.js`): the pad Properties block (modes, slope boxes, envelope, quantities, warnings), `sides::set_prop` and `civil.sides` `padProp`, the `C-GRAD-WALL` plan layer, the walls mesh in the 3D site scene, pad side warnings in Problems; 3 tests + a UI command test.
- 2026-12-15 FP14.civilcraft.32: merge order and clip boundaries on the graded surface (`surface-merge.js` `clipPatch` and the project integration): clipped patches with holes and the clip-edge step, the `merge` key in the project file (cleaned, ids in `seq`, deps), merge order and clips on the grading items, ownership in `volumes` (`not` / `under` / `clip`), `markShown` daylight / rays / lines / outline, `groundAreas` into `gridEg`; 5 tests from the merge test.
- 2026-12-15 FP14.civilcraft.31: GIS polygon sets (`gis-poly.js`): area / perimeter / bbox / point in / boundary, the edge-split boolean union / intersect / difference / unionAll, circle and capsule, clipLine, point / line / polygon buffers; `gp.*` ops; 4 tests from the gisanalysis test plus the `sections.js` surfaceSection exactness test.
- 2026-12-15 FP14.civilcraft.30: choosing how points become the ground (`gridding.js`): all 19 methods (IDW, nearest, moving average, Shepard, natural neighbours, regression, local polynomial, RBF, minimum curvature, kriging and its error, cokriging, ABOS, six data metrics), areas with their own method, breaklines and boundary, project `surface.method` and the report words; `grid.*` ops, 10 tests.
- 2026-12-15 FP14.civilcraft.29: the pure part of surface merge (`surface-merge.js`): merge record cleaning, order and sort, clips that apply to an item, splitRuns / keyhole / crossings, edgesNoWalls, owned / visibleRuns / clipBreaklines, cleanAreaGrid; `sm.*` ops, 7 tests.
- 2026-12-15 FP14.civilcraft.28: volumes between two surfaces (`surface-volume.js`): exact triangle-prism and grid-cell cut / fill / net, outlines, shrink / swell, depth bands, CSV, project `volSurfaces` read / written, `civil.volsurface`, `vs.*` ops, 11 tests.
- 2026-12-14 FP14.civilcraft.12: terrains from feature lines (`terrains.js`): cleanTerrain, terrainData (stroked features, missing/open notes), buildTerrain (boundary, holes, hull, stats), clipRuns, terrainDeps, project file terrains/proposedFrom; feature stroke + flatten/stroking; `terrain_objects` cleanObjects/joinParts; `civil.terrains`, `tn.*` ops, 3 tests.
- 2026-12-14 FP14.civilcraft.11: house platforms and free sections (`terrain-section.js`, `platform.js`): exact section cut along a polyline, depth map / classes / spot levels, plane and ramp pads, free sections with CSV and SVG; `ts.*`/`plat.*` ops, `civil.platform`, 4 tests from the JS tests.
- 2026-12-14 FP14.civilcraft.10: extra TIN surfaces (`extra-surfaces.js`): clean / compact TINs, the project API over `state.surfaces` and `xtins` (add one undo step, remove, rename, show, use as ground, export / 3D views), file `surfaces` read and written, `civil.extrasurface`, 3 tests from the JS test.
- 2026-12-14 FP14.civilcraft.9: editing the existing ground (`surface-edit.js`): simple-boundary edits, clean edits (add/rm/tri/line/flip), `triangleAt` / `nearestVertex` / `flipAt` / `crossedBy`, `buildEdited` / `editTin`, report `edits`, project file `surface.edits`, `eg()` applies them; `se.*` ops, `civil.surfaceedit`, 3 tests from the JS test.
- 2026-12-14 FP14.civilcraft.8: terrain filters and template regions (`terrain-filters.js`, `terrain-regions.js`): match records and matching features / objects, add-by-filter and update over state, export / import, region has / bounds / outlines / spans; feature `tag` and `construction` saved; project `terrainFilters`; `tf.*`/`treg.*` ops, `civil.terrainfilter`, 3 tests from the JS CV.6 section.
- 2026-12-14 FP14.civilcraft.7: terrain from contours (`ground-surface.js`): contour levels and checks, simplify / two-point placement, flat-triangle fixing, the ground builder with thinning and `groundFromContours`; `surface.flatFix` in `eg()`, `ground.*` ops, `civil.ground` (build keeps the TIN in the project), 3 tests from the JS test.
- 2026-12-14 FP14.civilcraft.3: the shared unit table and unit preferences (`unit-table.js`, `unit-prefs.js`): 69 units with their exact fractions and marks, convert / parse / format (ft-in, dms, H:V, rise:run), $INSUNITS, the prefs model, `civil.units`, `unit.*` ops and 3 tests from node runs.
- 2026-12-14 FP14.civilcraft.2: CivilCraft survey check and level reader (`survey.js`): plain text, levels from text and block attributes, the import check (units, CRS, far origin, flat contours, outliers, duplicates), Problem rows, `civil.survey`, `survey.*` script ops and 4 tests from node runs of the module.
- 2026-12-14 FP14.civilcraft.1: CivilCraft's first catch-up slice from the 0.14.0 JavaScript (its baseline is 0.5): building masses and zoning limits in `cc-civil` (`massing.rs`, `zoning.rs` incl. the per-line mitre of `sitelines.js`), carried in `civilcraft.json`, `civil.mass` / `civil.zone` commands, `mass.*` / `zone.*` script ops, the 0.14.0 CivilCraft catalog layered over 0.5, a Building masses / Zoning block in the left panel, and 6 ported tests from `test-civilcraft-massing.mjs`. Plan: `docs/forward-port-civilcraft-0.14.md`.
- 2026-12-17 FP14.detailcraft.76: DetailCraft plate/floor shell solve (prepareShell/runShellSet/plateNodeResults); 2 tests.
- 2026-12-14 FP14.detailcraft.75: DetailCraft plate shell element (plateAxes/plateStiffness/resultants); 2 tests.
- 2026-12-14 FP14.detailcraft.74: DetailCraft app/fem hinge plastic capacity/gauge; 1 test.
- 2026-12-14 FP14.detailcraft.73: DetailCraft app/fem stories (masses/stories/drifts); 1 test.
- 2026-12-14 FP14.detailcraft.72: DetailCraft frame-solve second-order (subdivide, axial iteration, mapped result); 1 test.
- 2026-12-14 FP14.detailcraft.71: DetailCraft frame-concrete driftRows; 1 test.
- 2026-12-14 FP14.detailcraft.70: DetailCraft story drifts and Rayleigh periods; 2 tests + G_ACC correction.
- 2026-12-14 FP14.detailcraft.69: DetailCraft frame-concrete floorWeights; 1 test.
- 2026-12-14 FP14.detailcraft.68: DetailCraft frame-solve solveFrame first order (cases + combos); 1 test.
- 2026-12-14 FP14.detailcraft.67: DetailCraft frame-solve runSet/totals/solve_case; 1 test.
- 2026-12-14 FP14.detailcraft.66: DetailCraft frame-solve prepare (frame-only); 1 test.
- 2026-12-14 FP14.detailcraft.65: DetailCraft frame-solve eigSym3/solveBand; 1 test.
- 2026-12-14 FP14.detailcraft.64: DetailCraft frame-solve loadSet; 1 test.
- 2026-12-14 FP14.detailcraft.63: DetailCraft frame-solve condense/condenseLoads/rcm; 1 test.
- 2026-12-14 FP14.detailcraft.62: DetailCraft frame-solve localK/addGeometric; 1 test.
- 2026-12-14 FP14.detailcraft.61: DetailCraft frame-solve equivalentLoads/pieces; 1 test.
- 2026-12-14 FP14.detailcraft.60: DetailCraft frame-concrete problemsOf (RC/drift shared problems); 1 test.
- 2026-12-14 FP14.detailcraft.59: DetailCraft loads-sources catalogue (31 sources/16 unconfirmed); 1 test.
- 2026-12-14 FP14.detailcraft.58: DetailCraft frame-concrete seismicCases (ELF load cases on diaphragms); 1 test.
- 2026-12-14 FP14.detailcraft.57: DetailCraft concrete rcOf (forms to bars/ties -> cleanRc); 1 test.
- 2026-12-14 FP14.detailcraft.56: DetailCraft RC frame checkRcFrame (section setup, P-M, Bresler, beam/column/shear checks); 1 test.
- 2026-12-14 FP14.detailcraft.55: DetailCraft rc-design cleanRc and non-sway magnification; 1 test.
- 2026-12-14 FP14.detailcraft.54: DetailCraft plate/diaphragm/area-load cleaning wired into cleanFrame; 2 tests.
- 2026-12-14 FP14.detailcraft.53: DetailCraft concrete settings/material/stiffness/diaphragm/floor helpers; 1 test.
- 2026-12-14 FP14.detailcraft.52: DetailCraft frame member axes and total-load expansion; 1 test.
- 2026-12-14 FP14.detailcraft.51: DetailCraft frame model cleaning (cleanFrame/cleanShape/cleanLoad); 1 test.
- 2026-12-14 FP14.detailcraft.50: DetailCraft frame section properties and analysis sections helpers; 2 tests.
- 2026-12-14 FP14.detailcraft.49: DetailCraft joint-check jointDesc/checkOne/checkAll; 1 test.
- 2026-12-14 FP14.detailcraft.48: DetailCraft EN checkConnection and sheartab/endplate/baseplate/gusset checks; 1 test.
- 2026-12-14 FP14.detailcraft.47: DetailCraft EN 1993-1-8 joint resistance formulas; 1 test.
- 2026-12-14 FP14.detailcraft.46: DetailCraft frame design checkFrame driver; 1 test.
- 2026-12-14 FP14.detailcraft.45: DetailCraft frame-solve diagram and member extremes; 1 test.
- 2026-12-14 FP14.detailcraft.44: DetailCraft joint-check adapter helpers (designOf, typedForces, enValues); 1 test.
- 2026-12-14 FP14.detailcraft.43: DetailCraft hollow-section member checks (RHS/SHS/CHS); 1 test.
- 2026-12-14 FP14.detailcraft.42: DetailCraft EN 1993-1-1 member checks (I-shapes); 1 test.
- 2026-12-14 FP14.detailcraft.41: DetailCraft AISC 360-16 member checks (I-shapes); 1 test.
- 2026-12-14 FP14.detailcraft.40: DetailCraft weld checks driver and perimeter segments; test against node.
- 2026-12-14 FP14.detailcraft.39: DetailCraft weld group math (groupProps, line forces, segment checks, settings);
  1 test.
- 2026-12-14 FP14.detailcraft.38: DetailCraft frame design foundation (grades, cleanDesign, NA tables, shapeOf, utilRamp);
  1 test.
- 2026-12-14 FP14.detailcraft.37: DetailCraft model foundation key and extra footing checks/tests.
- 2026-12-14 FP14.detailcraft.36: DetailCraft foundation checkFooting checks; test from test-foundation.
- 2026-12-14 FP14.detailcraft.35: DetailCraft foundation settlement, pile groups, retaining walls and cleanFoundation;
  test extended.
- 2026-12-14 FP14.detailcraft.34: DetailCraft foundation pressure plane/development helpers; 1 test.
- 2026-12-14 FP14.detailcraft.33: DetailCraft erection crane setup/capacity (cleanChart, capacityAt, cleanCrane,
  cleanSetup); 1 test.
- 2026-12-14 FP14.detailcraft.32: DetailCraft RC loose-bar groups (`looseGroups`); test against node.
- 2026-12-14 FP14.detailcraft.31: DetailCraft framing panel SVG and placed members (`panelSvg`, `placePanel`); test
  extended.
- 2026-12-14 FP14.detailcraft.30: DetailCraft framing panels core (wall/floor/roof, cut list, nest, problems, clean
  file part); 1 test.
- 2026-12-14 FP14.detailcraft.29: DetailCraft shaped plate marks (canonical shape + holes) and outline-refit hole
  invariance; 1 test.
- 2026-12-14 FP14.detailcraft.28: DetailCraft IFC shaped plate export (arbitrary profile with voids, indexed
  polycurve arcs, true extrusion); 1 test.
- 2026-12-14 FP14.detailcraft.27: DetailCraft shaped plate shop drawing (true outline, point table, holes, dims,
  area/title block); 1 test.
- 2026-12-14 FP14.detailcraft.26: DetailCraft supplier needs from nest and `supply` file key persistence; extended
  supply test.
- 2026-12-14 FP14.detailcraft.25: DetailCraft supplier stock/lead-time engine (`lib-supply/supply.js`): CSV,
  supply file part, addSource, check and problems; 1 test.
- 2026-12-14 FP14.detailcraft.24: DetailCraft NC1 shaped plate contours (AK/IK with arc radii); 1 test.
- 2026-12-14 FP14.detailcraft.23: DetailCraft RC mesh wires (`meshWires`); test against node.
- 2026-12-14 FP14.detailcraft.22: DetailCraft clipboard shape fields + setAttach: copied attach remap, outline copy,
  model set_attach; 1 test.
- 2026-12-14 FP14.detailcraft.21: DetailCraft plate model integration and built-up beam edit path: member shape
  fields, version-3 read/write, shapeMember, build outline/attach/asmAs and weights, marks family, Tx builtup
  add/update; 2 tests.
- 2026-12-14 FP14.detailcraft.20: DetailCraft RC loose bars (`rc/loose.js` geometry part): barFor, bends, classify,
  tidy, arcVertex and cleanLoose; 1 test.
- 2026-12-14 FP14.detailcraft.19: DetailCraft RC welded mesh (`rc/mesh.js`): clean sheet/layer, lay sheets at
  cover with laps/openings/moves, marks and order list; 1 test.
- 2026-12-14 FP14.detailcraft.18: DetailCraft tapered built-up beam geometry (`builtup.js`): clean/checked, plate
  geometry and builtupOf; 1 test against node values (edit path/model fields open).
- 2026-12-14 FP14.detailcraft.17: DetailCraft plate world placement (`plate.js`): rotationFor, worldLoops,
  worldCorners, plateFromWorld; 1 test.
- 2026-12-14 FP14.detailcraft.16: DetailCraft ASCE 7 loads (`loads-asce7.js`, `windCase`): periods, Cs, ELF,
  floor/wind load cases, drift check; 2 tests from the shared frame test.
- 2026-12-14 FP14.detailcraft.15: DetailCraft RC anchorage (`rc/anchorage.js`): ACI/EC2 development, hooks, laps and
  bond helpers; 1 test against node values.
- 2026-12-14 FP14.detailcraft.14: DetailCraft full 0.14.0 catalog overlay (all keys the 0.14 catalogs add to or
  change from 0.5: 3,019 en, 2,741 es-MX).
- 2026-12-14 FP14.detailcraft.13: DetailCraft 0.14 column flange stiffeners in build (`connections.js`,
  `build.js`): clipped-outline stiffener plates at beam flange levels, welds and problems, outline-aware part weight;
  1 test from the shared stiffener test.
- 2026-12-14 FP14.detailcraft.12: DetailCraft shared undo reporter protocol (`undo-report.js`) and My objects
  `sizeText` (`keep-store.js`); 1 test.
- 2026-12-14 FP14.detailcraft.11: DetailCraft connection templates (`conn-templates.js`): template clean/replace,
  file and local lists, project `connTemplates` add/remove/save/read, end-plate fitting (width, gauge, column
  stiffener width/clip); endplate defaults gain the 0.14 `cst*` params and `stiffFull`/`maxStiffClip`; 2 tests.
- 2026-12-14 FP14.detailcraft.10: DetailCraft RC section and ACI 318-19 checks (`rc-section.js`, `rc-aci318.js`):
  strain-compatibility sections, beam flexure/shear, P–M interaction and pmRatio, torsion threshold; 2 tests from the
  shared frame test.
- 2026-12-14 FP14.detailcraft.9: DetailCraft shaped plates and cutting DXF (`plate.js`, `cutfile.js`): outline
  geometry/cleaning/canonical signature, plateDxf/cutFiles; 2 tests from the FX.852 test.
- 2026-12-14 FP14.detailcraft.8: DetailCraft ASCE 7 wind/seismic/combinations (`wind-asce7.js`, `seismic-asce7.js`,
  `spectrum-asce7.js`, `combos-asce7.js`): wind pressures and storey forces, site values/systems/USGS parse,
  design spectra, LRFD/ASD combinations; 4 tests from the shared JS test.
- 2026-12-14 FP14.detailcraft.7: DetailCraft reinforced-concrete helpers (`rc/bars.js`, `rc/setout.js`,
  `rc/schedule.js`, `rc/laps.js`): bar bends/hooks/segments/cut lengths, setout rules, bar marks and schedule, lap
  plans/stagger/marks; 3 tests against node oracles.
- 2026-12-14 FP14.detailcraft.6: DetailCraft slices' clippy closure (`cc-detail` clippy `-D warnings` clean).
- 2026-12-14 FP14.detailcraft.5: DetailCraft's shared My objects folder tree (`myobjects/folders.js`): path rules,
  tree, move/rename/drop/remove plans, search and still-empty; 1 test ported from the shared JS test.
- 2026-12-14 FP14.detailcraft.4: DetailCraft plant steel (`plantsteel/plantsteel.js`): OSHA/ISO rules with citations,
  defaults, clean, build for rack/platform/guard/ladder, cut list and CSV, platform edges and `detail.plantsteel`;
  3 tests ported from the JS test.
- 2026-12-14 FP14.detailcraft.3: DetailCraft rebar congestion (`congestion.js`): clear-spacing need, the footing
  congestion map, tight share, heat ramp, Problems and the `detail.congestion` command; 3 tests.
- 2026-12-14 FP14.detailcraft.2: DetailCraft elevation depth (`elevdepth.js`): project default and per-elevation depth
  with the reference's validation, model edits/undo/file, elevation sheet band and sub-title, 3D cut planes and the
  `detail.elevdepth` command; 3 tests.
- 2026-12-14 FP14.detailcraft.1: DetailCraft's 0.12.1 and 0.14.0 language additions (en + es-MX overlays over the
  frozen 0.5 catalogs, laid over at run time) and all 33 new English help topics are in; plan in
  `docs/forward-port-detailcraft-0.14.md`.
- 2026-12-25 PAR-012: PartCraft sheet metal continuation: `cc-manifold` `CrossSection::Offset` (Clipper2's `ClipperOffset`, closed paths, four joins) and `Manifold::Slice`, `cc_part::sheet_join` (`joinByBend`), and the `sheetjoin` and `sheetseam` installers with `sheetsBefore`/`turnOver`/`moveFlat`/`slab`/`growWall`/`wallOf`/`hingeOn`/`bentFrom`/`seamRelief`/`gapFor`; 81 Node-oracle hashes (3 new: join, seam, seam with round relief), 5 unit tests for the new pieces, and the wasm-parity `offset_slice` test (13 offset cases, 5 slices); open: `sheetjog`/`sheetbend`/`sheetcorner`/`sheetrip`/`sheetform`/`sheetconvert`, their helpers, `sheet-rebend.js`, `sheet-form.js` geometry, `outlineRectangle` and `Manifold::Project`.
- 2026-12-25 PAR-011: PartCraft sheet metal 5/5 (partial): the edge flange (`sheetflange` with `upPoint`/`legLength`/`legAt`/`profiled`/`segmented`) and `sheet-profile.js` `flangeOutline` in `cc_part::sheet_profile`, `Out.info`, `kernel::resolve_point`, `part::build_deps`, lineage.js `orderOf`/`stepOf`/`place`/`before`/`setLines` with the `order` argument of `namedFaces`, and `meshfaces` surface `join`/`split`/`noSpread` with the 0.15 ORS4.27 joined surfaces and the 0.15 MW.896 same-name plane merge; 78 Node-oracle hashes (31 new; `flange_arc` compared loosely for union triangulation); open: the eight remaining installers, their helpers, `sheet-form.js` shape geometry and `cc-manifold` `offset`/`slice`.
- 2026-12-25 PAR-010: PartCraft sheet metal 4/5: the `sheetbase`, `sheethem`, `sheetcontour` and `sheetmiter` installers of `sheet-mesh.js` in `cc_part::sheet_mesh` (with `openChain`, the plate and open-chain bent paths, the hem variants, the folded contour chain and the mitred edges), `Ctx::sheetmetal`/`Regen::sheetmetal`, the `kernel.rs` dispatch and `sheetbase` out of `exact_only`, and `meshfaces` `EdgeRec` `pts`; 2 tests and 47 Node-oracle hashes (`tests/asm_sheet_mesh_installers_oracle.mjs`, `tests/sheet_mesh_installers_oracle.rs`); open for 5/5: the nine other installers, the rest of lineage.js and the shape geometry of `sheet-form.js`.
- 2026-12-25 PAR-009: PartCraft sheet metal 3/5: the rest of `sheetmetal.js` in `cc_part::sheetmetal` (type tables and defaults, limits, predicates, `segmentPlan`/`segmentReliefs`/`freeSegment`, `flangeLengthTo`/`upToLength`, bend order and `bendTableCsv`, bend tables, `lineChain`, `bentProfile`/`flatOfProfile`), the sheet-form data checks in `cc_part::sheet_form`, `read_sheet` for all thirteen sheet types with `sheetDeps`, `part.rs` `TYPES`/names/defaults for the thirteen types and the remaining sheet parameter fields; 1 test and 16 Node-oracle hashes (`tests/asm_sheetmetal_oracle.mjs`, `tests/sheetmetal_oracle.rs`); open for 4/5..5/5: the thirteen `installSheetMesh` feature builders, wiring into `kernel.rs`, lineage.js `setLines`, and the shape geometry of `sheet-form.js`.
- 2026-12-25 PAR-008: PartCraft sheet metal 2/5: the solid builders of `sheet-mesh.js` in `cc_part::sheet_mesh` (`prism`, `sweep` on `Manifold.warp`, `miterSolid`, `attach`, `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge` with brep.js `findEdge` and `describeName`), `cc_part::lineage` (`lineScore`, `edgeScore`, `edgeLines`), `meshfaces` `was`/`line`/`lines`/`alt`, and `cc-manifold` `Manifold::warp`; 3 tests and 13 Node-oracle hashes (`tests/asm_sheet_mesh_solids_oracle.mjs`, `tests/sheet_mesh_solids_oracle.rs`, run against manifold-3d 3.5.4); open for 3/5..5/5: the thirteen `installSheetMesh` feature builders, the rest of `sheetmetal.js`, wiring into `kernel.rs`/`part.rs`/`readers.rs`, and lineage.js `setLines`.
- 2026-12-24 PAR-007: PartCraft sheet metal 1/5: the foundation of `sheet-mesh.js` in `cc_part::sheet_mesh` (the flat maps `panelLocal`, `panelPoint`, `panelFlat`, `secOf`, `secDirs`, `bendFlat`, `faceARadius`; the small geometry `signedArea`, `ccw`, `clipLoops`, `clipKeep`, `areaOf`, `nearLoops`, `rect`; the section polygons `cutSection`, `sectionPoly`, `segCount`; the sheet state `newState`, `stateFor`, `edit`, `store`, `allowance` with the `sheetmetal.js` helpers `sheetOf`, `ownBendOf`, `bendOf`; the edge finders `sizeOf`, `panelAt`, `straightEdge`, `arcEdge`, and `minGap`/`RMIN`); 1 test and 12 Node-oracle hashes (`tests/asm_sheet_mesh_oracle.mjs`, `tests/sheet_mesh_oracle.rs`); open for 2/5..5/5: the solid builders (`prism`, `sweep`, `miterSolid`, `attach`, `outlineLeg`, `attachArc`, `relief`, `offsetRun`, `needBody`, `pickedEdge`), the thirteen `installSheetMesh` feature builders, the rest of `sheetmetal.js`, and wiring into `kernel.rs`/`part.rs`/`readers.rs`.
- 2026-12-24 PAR-006: PartCraft ws-manufacture 6/6: the library, storage and solid halves of `cam-materials.js` in `cc_part::cam_materials` (`newMaterial`, `materialOf`, `isOwn`, `materialLabel`, `sameMaterial`, `exportMaterials`, `readMaterials`, `mergeMaterials`, the saved table over `Storage`), of `cam-machlib.js` in `cc_part::cam_machlib` (`newMachineDef` with its over spread, `EXAMPLES`, `exportMachines`, `readMachines`, `mergeMachines`, the saved machines, `applyMachineDef`, `changedFromMachine`, `workOriginAt`), and of `cam-fixtures.js` in `cc_part::cam_fixtures` (`newFixture`, `fixtureName`, `viseAroundStock`, `solids`, `smallestWidth`, `fixtureMesh`, `fixturesMesh`, `obstacles`, the named fixtures over `Storage`); 1 test and 19 Node-oracle hashes (`tests/asm_cam_lib_oracle.mjs`, `tests/cam_lib_oracle.rs`); open after the six slices: `machineModel` and its queries with the rest of `cam-offset.js`, `cam-blend.js` `edgePath`, `cam-2d.js` `sheetOf`, `brep.js` `findFace`/`findEdge`, the fixture check of `cam-fixtures.js`, `cam-paths.js`, and the ws-manufacture workspace (UI track).
- 2026-12-24 PAR-005: PartCraft ws-manufacture 5/6: the prim core of `cam-offset.js` in `cc_part::cam_offset` (`line`, `arc`, `circle`, `lengthOf`, `pointAt`, `tangentAt`, `reversePrim`, `reverseLoop`, `loopLength`, `subPrim`, `arcParam`, `distToPrim`, `closestOnPrim`, `splitAtLengths`), all of `cam-lead.js` (`leadPrim`, `leadClear`, `heightUnder`) and `cam-tabs.js` (`pointAtShare`, `shareOfPoint`, `arcOf`, `cornerSpans`, `checkShare`, `checkTab`, `zonesOf`, `tabPieces`), and the side/pin helpers of `cam.js` (`sideLimits`, `turnLine`, `pinDiaOf`, `proposePins`, `pinTwin`, `pinProblem`, `pinsMissingTwin`); 1 test and 4 Node-oracle hashes (`tests/asm_cam_lead_oracle.mjs`, `tests/cam_lead_oracle.rs`); open for 6/6: `machineModel` and its queries, the library halves of `cam-materials`/`cam-machlib`/`cam-fixtures`, `cam-paths.js`, and the workspace.
- 2026-12-24 PAR-004: PartCraft ws-manufacture 4/6: `cam-kin.js`'s rotary-axis solver in `cc_part::cam_kin` (`solveAngles`, `headMatrix`, `vectorOf`, `outputTransform`, `keepsZ`, `kinMessage`), all of `cam-cycle.js` in `cc_part::cam_cycle` (`PECK_BACKOFF`, `peckSteps`, `expandCycle`), and the runner of `cam-postdef.js` in `cc_part::cam_postdef` (`renderPost`: post interpreter and program writer for milling, lathes, rotary axes, probing and canned cycles); 3 tests and 10 Node-oracle hashes (`tests/asm_cam_post_oracle.mjs`, `tests/cam_post_oracle.rs`, `tests/fixtures/cam_post_fixture.json`); open: the machine model and side/pin helpers of cam.js, cam-paths.js, and the workspace.
- 2026-12-24 PAR-003: PartCraft ws-manufacture 3/6: `cam.js`'s study model in `cc_part::cam` (`newSetup`, `newStudy`, `newOp`, `defaultParams`, `cleanManualLines`, `manualNotRead`, `readPosts`, `readSketchGeo`, `readBlendLines`, `readSides`, `readOrient`, `readTwoSides`, `readSetup`, `readParams`, `patternRefusal`, `effectiveSetup`, `readStudy`) with the leaf modules (`cam_fmt`, `cam_origins`, `cam_machines`, `cam_kin`, `cam_lead`, `cam_tabs`, `cam_pattern`, `cam_materials`, `cam_machlib`, `cam_fixtures`), the `parsePost` parser in `cc_part::cam_postdef`, and `part.rs` reading `studies.manufacture`; 4 tests and 9 Node-oracle hashes (`tests/asm_cam_study_oracle.mjs`, `tests/cam_study_oracle.rs`); open: the machine model and side/pin helpers of cam.js, cam-paths.js, cam-postdef.js's runner, and the workspace.
- 2026-12-24 PAR-002: PartCraft ws-manufacture 2/6: the rest of `cam-holder.js` in `cc_part::cam_holder` (`new_holder`, `holder_discs`, `tool_outline`, `tri_top_in_disc`, `part_top`, `stock_top`, `place_offsets`, `create_check`, `holder_warnings`, `profile_from_mesh`, `flip_segments`, `saved_holders`, `save_holder`, `named_holders`); 4 tests and 14 Node-oracle hashes (`tests/asm_cam_holder_oracle.mjs`, `tests/cam_holder_oracle.rs`); open: cam.js (the study), cam-paths.js, cam-postdef.js and the workspace.
- 2026-12-24 PAR-001: PartCraft ws-manufacture 1/6: the tool-library model (`cc_part::cam_tools`: the tool record, `readTool` / `validateTool` / `describeTool`, feeds and speeds, `profile`, the library file and the saved library and cribs over a `Storage` callback) and `cc_part::cam_holder::read_holder`; 12 tests and 16 Node-oracle hashes (`tests/asm_cam_tools_oracle.mjs`, `tests/cam_tools_oracle.rs`); open: the rest of cam-holder.js, cam.js (the study), cam-paths.js, cam-postdef.js and the workspace.
- 2026-12-21 FP14.partcraft.114: P9 lip and groove model and reader (`lipgroove`: problem, cut sizes, wall beside, good sizes, readLipgroove; type, defaults and part reader); 2 tests (204 cc-part tests) and 9 Node-oracle hashes (`tests/asm_part_lipgroove_oracle.mjs`).
- 2026-12-21 FP14.partcraft.113: P9 cutter from outline model and reader (`cutter`: inPoly, nestOf, nearestOn, cleanCutter, cutterProblem, cutterFacts, readCutter; type, defaults, deps and part reader); 2 tests (202 cc-part tests) and 10 Node-oracle hashes (`tests/asm_part_cutter_oracle.mjs`).
- 2026-12-21 FP14.partcraft.112: P9 kerf bend and deform models, maths and readers (`kerfbend`, `deform_body`; types, defaults, deps and the part reader); 5 tests (200 cc-part tests) and 24 Node-oracle hashes (`tests/asm_part_kerfbend_deform_oracle.mjs`).
- 2026-12-21 FP14.partcraft.111: P9 helix and coil model, centre-line maths, closed / ground ends and file reader (`helix`; types, defaults, deps, file version and part reader); 4 tests (195 cc-part tests) and 19 Node-oracle hashes (`tests/asm_part_helix_oracle.mjs`).
- 2026-12-20 FP14.partcraft.110: orientation and plate core of asm-print-plate.js (`asm_print_plate`: downRot, suggestDown, orientMesh, boxOf, layPlates, meshVolumeOf); 1 test (191 cc-part tests) and 5 Node-oracle hashes (`tests/asm_print_plate_oracle.mjs`).
- 2026-12-20 FP14.partcraft.109: P9 emboss and gear models/readers (`emboss` with its wrap mapping and inlays, `gear` with every kind / field / optional 0.14 field, fields, defaults and deps; types, defaults and the part reader); 1 test (190 cc-part tests) and 13 Node-oracle hashes (`tests/asm_part_emboss_gear_oracle.mjs`).
- 2026-12-20 FP14.partcraft.108: P9 model/readers for dome, knurl, scaleface, corner relief and defeature (`dome`, `knurl`, `scaleface`, `corner_relief`, `defeature_model`; types, defaults and the part reader); 1 test (189 cc-part tests) and 9 Node-oracle hashes (`tests/asm_part_p9_oracle.mjs`).
- 2026-12-20 FP14.partcraft.107: part mate rules, standard parts and reference pictures (`mate_read`, `fastener_check` start, `refpic`, `refpic_file`; `mate` / `stdPart` / `refpics` / `refpicData` read by `part::read_part`); 1 test (188 cc-part tests) and 11 Node-oracle hashes (`tests/asm_part_mate_refpic_oracle.mjs`).
- 2026-12-20 FP14.partcraft.106: the rest of print-lists.js (`print_lists::clean_lists`, `lists_file_text`, `read_lists_file`, `load_lists`, `save_lists`, `keep_choice`, `choice_state`, `update_choice`, `effective_bed`, `body_material`, `body_own_material`, `group_by_material`, `mass_and_cost`, `fits_bed`, `weights`, `migrate_bed`, `add_entry`, `change_entry`, `remove_entry`), completing the module; 1 test (187 cc-part tests) and 16 Node-oracle hashes (`tests/asm_print_lists_oracle.mjs`).
- 2026-12-20 FP14.partcraft.105: print choice (`print_lists::clean_printer`, `clean_material`, `clean_choice`, `choice_nozzle`) read as `printChoice` by the part reader; 1 test (186 cc-part tests) and 7 Node-oracle hashes (`tests/asm_part_print_choice_oracle.mjs`).
- 2026-12-20 FP14.partcraft.104: print clearance and follow fields (`threads::good_print_clearance` / `followers` / `hole_followers` / `hole_made` / `made_size` / `read_hole_gap` / `sync_clearance` / `set_print_clearance`; `followClearance` on threads and modelled holes; `printClearance` read); 1 test (185 cc-part tests) and 13 Node-oracle hashes (`tests/asm_part_clearance_oracle.mjs`).
- 2026-12-20 FP14.partcraft.103: sheet metal limits and make rules (`sheet_limits` and `make_rules` complete for sheet-limits.js and make-rules.js), read as `sheetCheck` and `makeRules` by the part reader; 1 test (184 cc-part tests) and 10 Node-oracle hashes (`tests/asm_part_sheet_rules_oracle.mjs`).
- 2026-12-20 FP14.partcraft.102: expect.js checking half (`expect::shown`, `describe`, `check_expects`, `failed`, `side_from_text`); 1 test (183 cc-part tests) and 6 Node-oracle hashes (`tests/asm_expect_check_oracle.mjs`).
- 2026-12-20 FP14.partcraft.101: `expect.js` clean expectations (`expect::clean_expects`) read as `expects` by the part reader; 1 test (182 cc-part tests) and 9 Node-oracle hashes (`tests/asm_part_expects_oracle.mjs`).
- 2026-12-20 FP14.partcraft.100: `codePart`, feature `buildWhen` and `printFindings` in the part reader; 1 test (181 cc-part tests) and 4 Node-oracle hashes (`tests/asm_part_more_oracle.mjs`).
- 2026-12-20 FP14.partcraft.99: saved views in the part reader (`named_views::read_views` + `clean_views` against feature and body ids); 1 test (180 cc-part tests) and 6 Node-oracle hashes (`tests/asm_part_views_oracle.mjs`).
- 2026-12-20 FP14.partcraft.98: six more kept part-file settings (`combView`, `mirrored`, `webPage`, `paramSweep`, `deleted`, `exportOnSave` with the JS date parsing and toISOString); 1 test (179 cc-part tests) and 7 Node-oracle hashes (`tests/asm_part_keep_oracle.mjs`).
- 2026-12-20 FP14.partcraft.97: four small part-file keys (`part::read_part`: `fileColours`, `exportVisibleOnly`, `measureUnits`, `nozzle`); 1 test (178 cc-part tests) and 7 Node-oracle hashes (`tests/asm_part_extra_oracle.mjs`).
- 2026-12-20 FP14.partcraft.96: notes after a rebuild and note tables (`part_notes::resolve_items`, `resolve_notes`, `resolve_asm_notes`, `part_notes_in`, `on_label`, `notes_csv`), completing part-notes.js; 1 test (177 cc-part tests) and 11 Node-oracle hashes (`tests/asm_notes_resolve_oracle.mjs`).
- 2026-12-20 FP14.partcraft.95: topo-ref tables and lookup (`topo_refs::tables`, `ref_of`, `find`, `nearest`, `describe`, `resolve_list`), completing topo-refs.js; 1 test (176 cc-part tests) and 6 Node-oracle hashes (`tests/asm_topo_refs_oracle.mjs`).
- 2026-12-20 FP14.partcraft.94: laser controller forms (`laser::form_of` / `is_grbl` / `s_range` / `power_word` / `top_power` / `can_do` / `FORMS` / `CONTROLLERS` from laser-controllers.js); 1 test (175 cc-part tests) and 8 Node-oracle hashes (`tests/asm_laser_controllers_oracle.mjs`).
- 2026-12-20 FP14.partcraft.93: assembly link core (`asm_links::file_hash`, `link_of`, `is_edited`, `list_links`, `touch_link`, `break_link`, `seen_of` from asm-links.js); 1 test (174 cc-part tests) and 10 Node-oracle hashes (`tests/asm_links_oracle.mjs`).
- 2026-12-20 FP14.partcraft.92: drag-solve pins and joint path (`asm_drag::read_pins` / `is_pinned` / `set_pinned` / `path_joints` from asm-drag-solve.js); 1 test (173 cc-part tests) and 5 Node-oracle hashes (`tests/asm_drag_pins_oracle.mjs`).
- 2026-12-20 FP14.partcraft.91: offcut stock (`nest::flatten` / `loop_area` / `region_area` from nest.js and `nest_stock::clean_stock` / `new_stock` / `stock_id` from nest-stock.js) wired into read_assembly and the part reader; 2 tests (172 cc-part tests) and 4 Node-oracle hashes (`tests/asm_stock_oracle.mjs`).
- 2026-12-20 FP14.partcraft.90: stack-up CSV texts (`stackup::csv`, `csv_vector`, `csv_cell`), completing stackup.js; 1 test (170 cc-part tests) and 6 Node-oracle hashes (`tests/asm_stackup_csv_oracle.mjs`).
- 2026-12-20 FP14.partcraft.89: stack-up analysis (`stackup::analyze`, `normal_tail`, `from_picks`, `from_picks3`, `directions_for`, `projected`, `analyze_vector`, `from_gdt`, `general_tol`, `GDT_CHAR`, `ISO2768`); 1 test (169 cc-part tests) and 10 Node-oracle hashes (`tests/asm_stackup_analysis_oracle.mjs`).
- 2026-12-20 FP14.partcraft.88: note follow helpers (`part_notes::nearest_on`, `sketch_holds`); 1 test (168 cc-part tests) and 2 Node-oracle hashes (`tests/asm_notes_follow_oracle.mjs`).
- 2026-12-20 FP14.partcraft.87: note editing helpers (`part_notes::by_id` / `add_note` / `edit_note` / `add_reply` / `remove_note` / `renumber` / `counts` / `state_of` / `filtered`); 1 test (167 cc-part tests) and 8 Node-oracle hashes (`tests/asm_notes_edit_oracle.mjs`).
- 2026-12-20 FP14.partcraft.86: notes and stable references (`part_notes::clean_notes` / `clean_on` / `clean_asm_notes` with `topo_refs::clean_ref` from part-notes.js / topo-refs.js), wired into read_assembly and the part reader; 1 test (166 cc-part tests) and 5 Node-oracle hashes (`tests/asm_notes_oracle.mjs`).
- 2026-12-20 FP14.partcraft.85: the rest of code-template.js (`flatFields`, `readCode`, `writeCode`, `matchCode`, `readCodePart`) in `code_template`; 1 test (165 cc-part tests) and 5 Node-oracle hashes (`tests/asm_code_template_code_oracle.mjs`).
- 2026-12-20 FP14.partcraft.84: rest of laser-model.js (`jobFor`, `sValue`, rotary helpers, layer ops, burn order, settings copy/paste, sent state, all-off / put-back / only-this) in `laser`; 1 test (164 cc-part tests) and 10 Node-oracle hashes (`tests/asm_laser_rest_oracle.mjs`).
- 2026-12-20 FP14.partcraft.83: part reader reads `codeTemplates` and `laser` through code_template / laser; 1 test (163 cc-part tests).
- 2026-12-20 FP14.partcraft.82: Laser program settings (`laser::clean_job` + clean_op / new_layer / default_machine / clean_lines from laser-model.js) wired into read_assembly; 1 test (162 cc-part tests) and 7 Node-oracle hashes (`tests/asm_laser_oracle.mjs`).
- 2026-12-20 FP14.partcraft.81: code templates (`code_template::check_template` + `read_templates` from code-template.js) wired into read_assembly; 1 test (161 cc-part tests) and 4 Node-oracle hashes (`tests/asm_code_template_oracle.mjs`).
- 2026-12-20 FP14.partcraft.80: viewcube `basis` / `slerp_view` / `view_angle` + `named_views::blend_frame`, and part feature-id / face-name / body-id regexes raised to 16 digits as in the JS; 1 test (160 cc-part tests) and 5 Node-oracle hashes (`tests/asm_viewcube_oracle.mjs`).
- 2026-12-20 FP14.partcraft.79: stack-ups (`stackup::read_stackups`, unit, isVector, limits / sources from stackup.js) wired into read_assembly (grids un-verbatim fix); 1 test (159 cc-part tests) and 4 Node-oracle hashes (`tests/asm_stackups_oracle.mjs`).
- 2026-12-20 FP14.partcraft.78: grids of positions (`asm_place::read_grids` from asm-place.js) wired into read_assembly; `re::feature_id16` for assembly / mirror / grid plane feature ids; 1 test (158 cc-part tests) and 6 Node-oracle hashes (`tests/asm_grids_oracle.mjs`).
- 2026-12-20 FP14.partcraft.77: preserved blocks named views, motion spec, traces and pins (`named_views`, `motion_trace_read`, `asm_motion`) wired into read_assembly (savedViews cleaned, traces maxRef in seq; mirrors un-verbatim fix); 2 tests (157 cc-part tests) and 10 Node-oracle hashes (`tests/asm_preserved_oracle.mjs`).
- 2026-12-20 FP14.partcraft.76: mutable placement entry point (`asm::place_all_mut`) running the joint walk then placePatterns / placeMirrors / placeHoleSets with the copies' places written; 1 test (155 cc-part tests).
- 2026-12-20 FP14.partcraft.75: mirrored components (`asm_mirror`, asm-mirror.js) — symmetryPlane, hand/same mirrors, sub-assembly sets, break/delete/drop, worldPlane / mirrorPlace / placeMirrors, syncMirrors, readMirrors wired into remove_instance and read_assembly; 1 test (154 cc-part tests) and 13 Node-oracle hashes (`tests/asm_mirror_oracle.mjs`).
- 2026-12-20 FP14.partcraft.74: component patterns (`asm_pattern`, asm-pattern.js) — linear / circular / path matrices, add / edit / break / delete / drop, placePatterns, readPatterns wired into remove_instance and read_assembly; 1 test (153 cc-part tests) and 19 Node-oracle hashes (`tests/asm_pattern_oracle.mjs`).
- 2026-12-20 FP14.partcraft.73: component-pattern paths (`asm_path`, asm-path.js) — curveOf (lines / arcs / circles / splines by Gauss quadrature), worldPath, pathChoices, fitCount, turnBetween; 1 test (152 cc-part tests) and 9 Node-oracle hashes (`tests/asm_path_oracle.mjs`).
- 2026-12-20 FP14.partcraft.72: clearance distance, closest points and clash (`asm_clash`, asm-clearance.js) — local bvh.js BoxTree, closestPoints, checkClearance with interference touch and minGap, viewClearance, clashPoints, csvText; 1 test (151 cc-part tests), 5 Node-oracle hashes (`tests/asm_clash_oracle.mjs`) and Rust manifold checks.
- 2026-12-20 FP14.partcraft.71: simplified assembly copy (`asm_simplify`, asm-simplify.js) — 26-direction look / seenFrom, weld / cancel flaps, inner shells, simplify / simplifySteps, boxOf, joined on cc-manifold; 1 test (150 cc-part tests) and 12 Node-oracle hashes (`tests/asm_simplify_oracle.mjs`).
- 2026-12-20 FP14.partcraft.70: compute-worker packing op (`asm_pack_ops`, asm-pack-ops.js) — pack_opts and op_pack_volume with progress messages and answer; 1 test (149 cc-part tests) and 8 Node-oracle hashes (`tests/asm_pack_ops_oracle.mjs`).
- 2026-12-20 FP14.partcraft.69: assembly Parts tree rows (`asm_tree`, asm-tree.js) — familyName, asmRows with family / pattern / rigid folding and search, revealFlips; 1 test (148 cc-part tests) and 21 Node-oracle hashes (`tests/asm_tree_oracle.mjs`).
- 2026-12-20 FP14.partcraft.68: placed-part configuration entries (`asm_config`, asm-config-read.js) — readEntryCfg, labelOf, restoreSaved / baseOf, hasName / missingConfigs, cleaned and restored by read_assembly (plus `handedOf` and part-entry key order); 1 test (147 cc-part tests) and 8 Node-oracle hashes (`tests/asm_config_oracle.mjs`).
- 2026-12-20 FP14.partcraft.67: joint rest positions (`asm_rest`, assembly.js + asm-rest.js) — restOf / restProblem / readRest, awayFromRest, restTargets / dragReturns / applyTargets, cleaned by read_assembly; 1 test (146 cc-part tests) and 16 Node-oracle hashes (`tests/asm_rest_oracle.mjs`).
- 2026-12-20 FP14.partcraft.66: "What makes an assembly slow?" (`asm_slow`, asm-slow.js) — tris / build-time report, heavy rows, advice rules, table and CSV; 1 test (145 cc-part tests) and 10 Node-oracle hashes (`tests/asm_slow_oracle.mjs`).
- 2026-12-17 FP14.partcraft.65: hole sets read / placed / dropped (`asm_holeset`, asm-holeset-read.js) wired into read_assembly, remove_instance and place_all; 2 tests (144 cc-part tests) and the Node-oracle hashes (`tests/asm_holeset_oracle.mjs`, 10 cases).
- 2026-12-17 FP14.partcraft.64: the voxel `Packer` of `asm-pack3d.js` — rotations / orient / surface cells, `place` with corner points and the shaped-part cell slide, `packVolume` / `restorePacker` / `fillWith`, cell-aware violations and hand moves; 2 tests (142 cc-part tests) and 16 Node-oracle hashes (`tests/asm_pack_oracle.mjs`).
- 2026-12-15 FP14.partcraft.63: pack summary / violations / move helpers (the voxel packer still open); 1 test (140 cc-part tests).
- 2026-12-15 FP14.partcraft.62: pack settings reader (`asm_pack`) wired into read_assembly; 1 test (139 cc-part tests).
- 2026-12-15 FP14.partcraft.61: read_assembly reads print through asm_print; 138 cc-part tests.
- 2026-12-15 FP14.partcraft.60: print settings reader (`asm_print` with print-lists cleaning); 1 test (138 cc-part tests).
- 2026-12-15 FP14.partcraft.59: read_assembly reads measureUnits through drawing_units::read_units; 137 cc-part tests.
- 2026-12-15 FP14.partcraft.58: part numbering reader / next numbers (`asm_numbering`), wired into read_assembly; 1 test (137 cc-part tests).
- 2026-12-15 FP14.partcraft.57: bomTree / bomTreeCsv (`asm_bom`); 1 test (136 cc-part tests).
- 2026-12-15 FP14.partcraft.56: `read_assembly` reads groups and couplings through asm_groups / asm_couple; 1 test (135 cc-part tests).
- 2026-12-15 FP14.partcraft.55: rigid groups and couplings modules, wired into insert/extract/update; 2 tests (134 cc-part tests).
- 2026-12-15 FP14.partcraft.54: sub-assembly insert / extract / copy / update; 1 test (132 cc-part tests).
- 2026-12-15 FP14.partcraft.53: sub-assembly editing — unlink/rename/treeRows/remove/dissolve and hashOf/sourceHash/editedHere; 1 test (131 cc-part tests).
- 2026-12-15 FP14.partcraft.52: `asm_sub::drop_from_subs` (empty groups, gone ties / roots / map entries, ties recomputed); 1 test (130 cc-part tests).
- 2026-12-15 FP14.partcraft.51: sub-assembly reader (`asm_sub`) and `read_assembly` reading `subs`; 1 test (129 cc-part tests).
- 2026-12-15 FP14.partcraft.50: assembly state behaviours — capture/update/rename/delete/keep-colors/apply/match/drop; 1 test (128 cc-part tests).
- 2026-12-15 FP14.partcraft.49: assembly unload model (`asm_unload`) and the states reader (`asm_states`); `read_assembly` validates part boxes and states; 2 tests (127 cc-part tests).
- 2026-12-15 FP14.partcraft.48: contact sets (asm_contactset) validated and read by read_assembly; 1 test + read-back (125 cc-part tests).
- 2026-12-15 FP14.partcraft.47: version 5–17 assembly reader — VERSION 17, instance/joint/part extras, version ladder, clearance pairs round-trip, unported blocks kept verbatim; 124 cc-part tests.
- 2026-12-15 FP14.partcraft.46: P8 assembly data readers — clearance settings (`asm_clearance`), contact studies (`asm_contact`), file links (`asm_links`), kept by `read_assembly` (link, contactStudy, clearance gap); 4 tests (124 cc-part tests). Open: the rest of P8 and the version 5–17 reader.
- 2026-12-15 FP14.partcraft.45: `text_font` layout compared byte for byte with the JS under Node (7 cases, FNV-1a hash of `JSON.stringify(layoutText(...))`; oracle script `apps/partcraft/part/tests/text_font_oracle.mjs`); 1 test (120 cc-part tests).
- 2026-12-15 FP14.partcraft.44: font layout (`text-font.js`) and the sketch text editor — TrueType reader + Liberation fonts, layout/bake/add/change, Text tool, full panel rows, text delete; 2 tests (119 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.43: sketch text editing UI — texts drawn and picked on their letters, dragged, and a properties block with x / y / angle (`part.textfields`); UI check clean. Open: text-font.js and the words/font/size/style/stencil rows.
- 2026-12-15 FP14.partcraft.42: parameter panel — parameter sources and sliders in `cc_part::params` (from/slider/fav/precise fields, cleanFrom/cleanLink/cleanSlider, nozzle/plain steps, sliderStops/nearestStop/onStop/snapToNozzle, unsourced/guesses/preciseRefusal) plus the panel's source line and slider row; 2 tests (117 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.41: undo report hook in `PartView` (commit/undo/redo queue edit.done, `undo_message`, part.undoprobe/part.undorun commands) and the markmenu-pc model in `cc_part::marking_menu` (CONTEXTS, DEFAULT_RINGS, context_of, ring_slots, clean_rings); 1 test (115 cc-part tests), UI check clean. Open: ring drawing/gestures, settings rows, window event bridge.
- 2026-12-15 FP14.partcraft.40: sketch dimension labels in the part's units — `dim_geometry_units` / `label_boxes_units` (`part_units::label`, driven brackets, box width), wired through the sketch editor, hit test, label drag and edit box; UI check clean.
- 2026-12-15 FP14.partcraft.39: Settings › General › Units dialog model in `cc_part::unit_settings` (`dialog`, `UnitRow` / `KindView`, `name_of`); 1 test (114 cc-part tests). Open: the egui dialog rendering and storage wiring.
- 2026-12-15 FP14.partcraft.38: My objects network client in `cc_part::my_objects` — `MyObjectsClient` over a host `MyObjectsFetch` trait (call, list, listAll, file, keep, remove, itemJson, previewText, listQuery); 2 tests with a fake transport (113 cc-part tests). Open: the panel UI, platform fetch, IndexedDB backend.
- 2026-12-15 FP14.partcraft.37: the mesh import feature — `mesh_import::mesh_of` (decoded mesh + flat faces), `kernel::feat_import` (units/up, flat-face candidates, round surfaces, ops, reference bodies, import errors), the part reader's import mesh branch and the `part.useobject` UI command (`PartView::use_object`); 2 tests (111 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.36: "Use as a part" preparation in `cc_part::my_objects` — `prepare_use_part`, `report_json`, `UsePartPrepared` / `UsePartRefusal` (body mesh, repair, closed check, import props with the report); 1 test (109 cc-part tests). Open: the UI command and the kernel import feature builder.
- 2026-12-15 FP14.partcraft.35: My objects panel pure client/save pieces in `cc_part::my_objects` — `file_name`, `item_save_text`, `app_slug_ok`, `preview_is_svg`, `item_ref_ok`, `parse_list`, `api_result`; 2 tests (108 cc-part tests).
- 2026-12-15 FP14.partcraft.34: My objects keep-store model in `cc_part::my_objects` — `KeepStore` (two stores, atomic replace_all, bytes fill, get/all/folders/clear, fail codes), `is_uuid`, `token_ok`, `item_from_text`; 2 tests (106 cc-part tests).
- 2026-12-15 FP14.partcraft.33: sketch text file reader — `sketch_text::read_texts` wired into `sketch::read_sketch` (untrusted text records checked and cleaned in JS order, ids in the sketch id space, `text.bad*` / `text.too_big` refusals); 1 test (104 cc-part tests).
- 2026-12-15 FP14.partcraft.32: sketch-text.js and sketch-text-stencil.js in `cc_part::sketch_text` — textLoops / textBox / textHit / textById / removeTexts / allTextLoops / usesTextSpacing and stencilOf / stencilLoops; text loops in sketch::profile, extent, bounds and thin_region::chains_of, and stencil bars in the kernel's cut extrude; 3 tests (103 cc-part tests). Open: readTexts, font layout, text UI.
- 2026-12-15 FP14.partcraft.31: next extrude — `feat_extrude` builds an end: "next" extrude (probe prism, body intersect, nearest flat face inside it, named face match, the shared plane rules, taper/two refusals); 1 kernel test (100 cc-part tests). Open: taper/twist+taper build, stencil bars.
- 2026-12-15 FP14.partcraft.30: taper-mesh.js pure parts (`taper_loops`, `level_of`, `taper_points`, `taper_surfs`) in `cc_part::taper_mesh`, and thin walls in the kernel's extrude and revolve (`thin_region::thin_feature` / `thin_sketch`); 4 tests (99 cc-part tests). Open: `taperSolid` (Manifold.warp), the taper feature, sketch text loops.
- 2026-12-15 FP14.partcraft.29: thin-region.js in `cc_part::thin_region` — chainsOf, offsetChain (mitred, fold / spline-corner refusals), chainPoints, signedArea, pointIn, polysTouch, offsetHolds, thinSketch (thin-wall sketches in / out / mid), thinFeature; 4 tests against the JS module run under node (95 cc-part tests). Open: sketch text loops, taper-mesh.js, kernel callers.
- 2026-12-15 FP14.partcraft.28: meshimport's STEP styles and STEP mesh — `step_styles`, `step_colour_runs`, `read_import_styles` and `mesh_from_step` (names, colours and per-face colour runs checked as saved; solids joined in mm with shared exact surfaces and per-triangle tags) in `cc_part::mesh_import`; 2 tests (91 cc-part tests).
- 2026-12-15 FP14.partcraft.27: meshimport's `read_zip` and `read_3mf` (zip central directory + stored/deflated entries, 3MF models, components, transforms, build items, units, support objects skipped, rels root path, all zip/3MF refusals) in `cc_part::mesh_import`, and `read_mesh_file` dispatches 3MF again; 2 tests (89 cc-part tests).
- 2026-12-15 FP14.partcraft.26: meshimport's `repair_mesh` and `planar_regions` in `cc_part::mesh_import` — weld, degenerate/duplicate drop, gap close, hole fill, shell orientation and the full report; flat faces merged and grouped by plane, with the JS module run under node as the oracle; 4 tests (87 cc-part tests).
- 2026-12-15 FP14.partcraft.25: keep-store's `keep_fail_code` error mapping in `cc_part::my_objects`, 1 test (83 cc-part tests). (Docs were missed in its commit; recorded here.)
- 2026-12-15 FP14.partcraft.24: meshimport's `encode_mesh` / `decode_mesh` (kept mesh round trip, round surfaces via read_round, kept_bad checks), 1 test (82 cc-part tests).
- 2026-12-15 FP14.partcraft.23: meshimport's exact-surface validation (`MAX_ROUND`, `read_surf`, `read_round`), 1 test (81 cc-part tests).
- 2026-12-15 FP14.partcraft.22: meshimport's `read_mesh_file` (size cap + STL/OBJ dispatch, 3MF refused), 1 test (80 cc-part tests).
- 2026-12-15 FP14.partcraft.21: meshimport's `clean_solid_name` and keep-store's `size_text`, 2 tests (79 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.20: meshimport's `sealedMesh` (directed-edge census, open/non-manifold counts, shells, report) in `cc_part::mesh_import`, 1 test (77 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.19: meshimport's report helpers in `cc_part::mesh_import` — `REPORT_KEYS`, `Report`, `read_report`, `report_lines`, 1 test (76 cc-part tests), UI check clean (after a host rustc SIGTRAP retry).
- 2026-12-15 FP14.partcraft.18: meshimport.js's `meshFormat`, `readStl` and `readObj` in `cc_part::mesh_import` (limits, errors, notes), 4 tests (75 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.17: extrude up to a face / an offset from it / a vertex — parallel height, slanted clip via `trim_by_plane`, clip-plane end candidate and end surface, the `model.brep_design.*` refusals; 1 kernel test (71 cc-part tests), UI check clean.
- 2026-12-15 FP14.partcraft.16: the parameter value box is editable — new `part.varvalue` command using `params::drive_var` solve-back and `length_names` for the part's unit; `cargo check -p cc-ui-egui --lib` clean.
- 2026-12-14 FP14.partcraft.15: `lengthNames` in `cc_part::params_part` (length variables and their uses) and the parameter list's length values shown in the part's unit; 70 cc-part tests; UI check clean.
- 2026-12-14 FP14.partcraft.14: the twist in the mesh kernel — `twist_solid` (2K levels, midpoint fans, triangulated caps, f32 mesh), `feat_extrude` builds a twist with one direction and blind/mid-plane, only cap candidates, sides `surf_other`; shared `cc_manifold::triangulate_polys` wrapper; 69 cc-part tests; UI check clean.
- 2026-12-14 FP14.partcraft.13: the twist mesher's pure part in `cc_part::twist_mesh` — `twistSteps`, `polyGroups`, `centroid`, `splits` with 3 tests (68 cc-part tests); `twistSolid` remains.
- 2026-12-14 FP14.partcraft.12: the size reader wired into PartCraft's boxes — feature fields, the sketch dimension box and generic feature rows show/read lengths in the part's unit (`part_units::show` / `read`, `is_formula`); `cargo check -p cc-ui-egui --lib` clean.
- 2026-12-14 FP14.partcraft.11: kernel extrude starts from its start plane and follows a direction along a line — `start_frame` in extrude and revolve, `lean_of` with the shear, `depth * cos` / `depthSq`, leaned caps and candidates; twist refused with its message until `twist-mesh.js` is ported; 3 kernel tests (65 cc-part tests).
- 2026-12-14 FP14.partcraft.10: the extrude feature in the file reader (`readers.rs`) — start / startOffset / startFace (`readStart`), dir / depthSq and twist, written only when used; `usesDesign` sees a start; 2 tests (62 cc-part tests).
- 2026-12-14 FP14.partcraft.9: first wiring of the landed models in PartCraft's UI modules — `part.units` and `part.rules` commands (dispatch + command table), the Part panel's Part units combo and Check rules button; `cargo check -p cc-ui-egui --lib` passes. One 5-line arm in gcons's `swsketch.rs` for the new expr logic nodes.
- 2026-12-14 FP14.partcraft.8: the full PartCraft 0.14.0 catalog overlay — the 14 386 keys 0.14 adds to 0.5 (en; 12 609 es-MX) in `apps/partcraft/part/lang/0.14.0/`, laid over the 0.5 catalog at run time (`cc_part::i18n::PART_0140`).
- 2026-12-14 FP14.partcraft.6: the pure parts of the project undo (`undo-report.js`, the state of `undo-hook.js`: UndoReporter and UndoHook, probe and run answers) and the marking menu (`marking-menu.js`: sectorOf, resolveRing, judgePress) in `cc-part`, with 6 tests.
- 2026-12-14 FP14.partcraft.5: My objects in `cc-part` — the folder tree of `myobjects/folders.js` (cleanPath, folder trees, the move / drop / remove plans, search) and PartCraft's `bodyMesh` from `my-objects-pc.js`; 3 tests ported from the JS suites. `meshimport.js` repair / encode, the panel and the keep-store remain.
- 2026-12-14 FP14.partcraft.4: Extrude along a line (`extrude-dir.js`: the lean, the shear matrix, a leaned point) and the start offset / start face (`start-offset.js`: `startMoves`, `startFrame`) in `cc-part`, with 4 tests. The kernel builders do not call them yet.
- 2026-12-14 FP14.partcraft.3: PartCraft's size boxes and part units — `typed-size.js` (the recursive-descent size reader and `isFormula`), `display-units.js`'s formatters and shop figures, `drawing-units.js` (units objects, figures, tolerances) and `part-units.js` (show / read / label, the last unit) in `cc-part`; `part.sizeUnits` in the file, no version bump. 12 tests.
- 2026-12-14 FP14.partcraft.2: PartCraft configuration rules (`config-rules.js`) in `cc_part::config_rules` — read/write, broken rules, one-pass checkRules with sets, off and conflicts, settle, followRules, ruleStates, range/oneOf expressions — with `expr.js` 0.14's `and` / `or` / `not` and the part file's `rules` key; 5 rules tests and the expression test from `test-config-rules.mjs`; the 74 `rules.*` catalog strings.
- 2026-12-14 FP14.partcraft.1: PartCraft's 0.14.0 forward-port begins (plan doc `docs/forward-port-partcraft-0.14.md`). The one table of units every app uses (`unit-table.js`: 69 units, exact fractions, marks, parse / format / convert, $INSUNITS) and the unit preference (`unit-prefs.js`: on / star, choices, default) are in `cc-part` with 12 ported tests; 700 generated parse and format cases match the JS module run under Node.
- 2026-12-24 MRK-001: MarkupCraft 0.16.0 page content reader (`cc_io_markup::base_content`: `read_page`, `edit_blocker`; prerequisites `base_lex` parse_ops and `base_fonts` font_info), 9 node-oracle tests.
- 2026-12-24 MRK-002: MarkupCraft 0.16.0 page content editor/writer (`cc_io_markup::base_content`: `object_range`, `transform_edits`, `recolor_edits`, `delete_edits`, `run_advance`, `text_edits`, `object_edits`, `apply_edits`, `append_content`; `base_lex` `splice`/`num`/`ascii`/`string_token`), 7 node-oracle tests.
- 2026-12-24 MRK-005: MarkupCraft 0.16.0 page content edits as data and working copy (`cc_io_markup::base_edit`: `clean_base`, `clean_pasted`, `with_move`/`with_patch`/`with_delete`/`with_added`/`with_nodes`/`with_picture`, `pasted_d`, `added_bytes`, `page_edits`, `build_working` with replacement pictures, the `McHelv` fallback and pasted form XObjects, `object_geom`, `flatten_d`, `shown`, `hit_test`, `in_rect`, `box_of`, `outline`, `nodes_of`, `move_node`, `content_from_list`), 13 node-oracle tests.
- 2026-12-24 MRK-007: MarkupCraft 0.16.0 content-stream writer and token values (`cc_io_markup::base_lex`: `write_ops` byte-exact round trip and `splice` edit path, `token_value`; `num` JS `toFixed(4)` spelling at 1e21 and above), 7 node-oracle tests.
- 2026-12-26 MRK-003: MarkupCraft 0.16.0 page content tool UI, slice 1/2 (`cc_markup::model` `Store.base`/`Op::Base`/`Tx::set_base`; `studio/ui-egui/src/baseui.rs` Content tool: pick, click/Shift-click/window select, move, grip resize, recolor/line width, delete, undo/put-back, edit points/words, overlay, Properties panel, working-copy rebuild for the view and Save; tests `baseui` 10 + `tests/base_state.rs`).
- 2026-12-26 MRK-006: MarkupCraft 0.16.0 Copy area tool UI (`studio/ui-egui/src/markuparea.rs`: rectangle/ellipse/freeform drag, the bar with shape/markups/resolution/Copy/Save as PNG/Copy as overlay/tint/strength, `areaCopy` prefs, `markup.area`, Edit › More entry, pointer/keys/overlay; `cc_io_takeoff::pdfread::render_region_rgba`; AREA_KEY handoff through `SharedStore`, clip fields with real size and overlay, paste as an image at its size, Save as PNG outbox; tests `markuparea` 6); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-008/011/012/013/014/015).
- 2026-12-26 MRK-008: MarkupCraft 0.16.0 Notes-tab tools UI (`studio/ui-egui/src/markupnotestools.rs`: Tasks tab Redline/permit CSV/HAZOP markers/progress details, the Notes tab's voice notes + decision form + list, Compare's List the changes with Copy and CSV; redline export and answers; `PdfView::notestools`, `Compare.changes`, `want_pick` values and `markup.redline`/`markup.permit`/`markup.progress`/`markup.hazop`/`markup.voice`/`markup.decision`/`markup.changes`; tests `markupnotestools` 9); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-011/012/013/014/015).
- 2026-12-26 MRK-011: MarkupCraft 0.16.0 Notes UI (`cc_markup::model` `rough_box`, `Store.notes_shown`/`default_scope`/`every_on`/`everything` and shared-only `on_sheet`/`all`, `notes::seal_private_on_pages`/`adopt_lists_on_pages`/`adopt_from_host_on_pages`; `studio/ui-egui/src/markupnotes.rs` Notes-tab pnotes block, passphrase/forget dialogs, pasteboard box/show/snapshot, sheet Note/Private tags, Properties scope control, lock/unlock/forget, prefs `notesShown`, Shift+H, `markup.notes` actions; `markuparea.rs` To the pasteboard; tests `markupnotes` 7 + `tests/notes_ui.rs` 3); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-012/013/014/015).
- 2026-12-26 MRK-012: MarkupCraft 0.16.0 pointer-ui touch path and wheel pad (`studio/ui-egui/src/markup_touch.rs`: `Touch`/`Pinch`/`Gesture`/`Tap`/`Press`/`Down`/`Consumed`/`Step`, `pinch`, deferred press tools, long press 500 ms, single-finger press/tap slop and double tap, `is_swipe`/`wheel_zoom` over `cc_markup::wheel_pad::PadDetector`; `pdfview` `touch_frame`/`touch_act`/`touch_long_press`/`sync_touch_mode`/`wheel_frame` from `egui::Event::Touch`, wheel and zoom events, `zoom_about`, Select double-click edit; `markuptools` `press_tool`/`pending_poly`/`cancel_drag`/`tolerance` and `touch` pick/grip tolerances; `markupfield` touch pin size/reach; `baseui` touch flag wired; tests `markup_touch` 9 + `pdfview` 7); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-013/014/015).
- 2026-12-26 MRK-013: MarkupCraft 0.16.0 Layers UI (`cc_markup::model` layer colour model: `clean_layer_color`/`clean_layer_color_str`, `LAYER_PALETTE`, `LayerState.color`, `layer_color`, `set_layer` colour patch, `load` colour; `cc_io_markup::write` `LayerIn.color` in `/MarkupCraftLayers`; `assets/lang/markupcraft/0.15.0/{en,es-MX}.json` + `i18n::LATER_0150`/`lang::MARKUPCRAFT_0150` for `layer.color`; `studio/ui-egui/src/markuplayers.rs`: the Layers fold row after Spaces with No layer, show/hide, lock/unlock, colour swatch, make current, count, rename and New layer, `LayerDlg`/`layers_dialog`/`layer_dlg_submit`, `layer_select` used by `markupprops`, `markup.layers` actions; `shell::fold_row_note`; tests `markuplayers` 6); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-014/015).
- 2026-12-26 MRK-014: MarkupCraft 0.16.0 New blank pages UI (`studio/ui-egui/src/markupblank.rs`: `BlankDlg`/`spec()` (`check()` errors, `clean_blank`), `markupblank::dialog` (paper ComboBox with Inches and Metric groups over `papers()`, Orientation/Grid radios, pages field, `new.grid.hint`, error, Cancel/Create), prefs `blank` (`load_prefs`/`store_prefs`/`keep_prefs`, `localStorage 'markupcraft.blank'`), `UiApp::blank_new`/`blank_make` (`PdfView::settle`, `untitled_name` with `UiApp::untitled_seq` → `Untitled-1.pdf`, `blank_pdf`, `open_file`, `new.done`), `UiApp::blank_dlg`/`untitled_seq`; entry points `markup.new` (`pdfcmd.rs`), sheet toolbar New (`PdfView::want_new`), Ctrl+N in MarkupCraft, hub tile `hint.button.new`; tests `markupblank` 3); MarkupCraft's remaining 0.16.0 queue is MRK-015 (Save a clean copy).
- 2026-12-26 MRK-015: MarkupCraft 0.16.0 Save a clean copy UI (`studio/ui-egui/src/markupslip.rs`: `PdfView::clean_markups` (`cc_markup::notes::clean_copy` + `is_shared_markup` pasteboard filter), `PdfView::save_clean` over a cloned clean store through `bake_with` (`Flatten::None`), outbox `<name> (clean).pdf` from `pnotes.clean.file` on `stem`, status `pnotes.clean.done`, `markup.clean`; `pnotes.clean` button in the Notes tab's pnotes block (`markupnotes.rs`), "Save a clean copy…" in the Pages menu (`markupedit.rs`, `input.cmd.file.save-clean`), `pdfcmd.rs` dispatch/doc; tests `markupslip` 3); MarkupCraft's 0.16.0 queue (MRK-001…MRK-015) is complete, honest gaps in docs/gaps.md.
- 2026-12-26 MRK-004: MarkupCraft 0.16.0 page content tool UI, slice 2/2 (`cc_io_markup::base_edit` `isolate_state`/`copy_content`, `cc_io_markup::pages::single_page_pdf`, `cc_markup::chest` content/items stamps + `stamp_tool`; `studio/ui-egui/src/baseui.rs` copy/cut/paste/duplicate page content, replace picture picker, put markups into the page, autosave `file_state`/`restore`, touch tolerances, `content_kinds`; `pdfview` content clip + paste dispatch + Content branches of the keys/toolbar/menu, single-letter tool keys (`b` = Content), placing a stamp made from a selection, `Dialog::StampName`; tests `baseui` 15 + `tests/base_content_clip.rs` 3 + `tests/chest_stamp.rs` 3); MarkupCraft's remaining 0.16.0 queue is the other UI slices (MRK-006/008/011/012/013/014/015).
- 2026-12-24 MRK-010: MarkupCraft 0.16.0 replace pages (`cc_io_markup::pages`: `replace_pages`, `retarget`, `drop_unreachable`, `frame_of`/`page_frames`; `cc_markup::pages`: `order_replace`, `Frame`, `same_frame`), 4 node-oracle tests; MarkupCraft's remaining 0.16.0 queue is UI-only.
- 2026-12-22 FP16: the 0.16.0 forward-port, chosen slices of a minor release (`docs/forward-port-0.16.0.md`). The new strings (FP16.1); LEADER (FP16.10), ATTOUT and ATTIN (FP16.11), MLEADERSTYLE list (FP16.12); UCSICON and UCSMAN (FP16.20), snap cycling (FP16.21), NEWTEMPLATE (FP16.22); DIMREBUILD angular (FP16.30), PBTABLE (FP16.31), text-free block matching (FP16.32). Version 0.16.0 (FP16.90).
- 2026-12-16 FP15.93: versions and tags are the plain number (0.15.0), with no `-rust` suffix.
- 2026-12-16 FP15.92: the READMEs give the version (0.15.0) and carry release notes.
- 2026-12-16 FP15: the 0.15.0 forward-port, chosen slices of a minor release (`docs/forward-port-0.15.0.md`). The new
strings (FP15.1); LAYMCH and COPYTOLAYER (FP15.10), LAYDUP (FP15.11), CHPROP and CHANGE (FP15.12), MOCORO (FP15.13);
US survey feet (FP15.20, in Studio FP15.23), SCRIPT (FP15.21), BESTFIT (FP15.22); QR timing squares (FP15.30),
"2 lines" (FP15.31), plain alias lists (FP15.32). Version 0.15.0 (FP15.90). The three slices were merged as REPO.14. After an independent read: SCRIPT wired into the
app windows (FP15.40), undo past 500 steps (FP15.41), long scripts read in one pass (FP15.42), UNDO inside a script
stops at its start (FP15.43). Docs: FP15.91.
- 2026-12-14 REPO.13: the print job crate's folder is `lib/print` (was `lib/cc-print`), like every other folder under
`lib/`; the package is still `cc-print`.
- 2026-12-14 SER252: after the merge of the Print dialog (SER251, pull request 1), two things measured on it and fixed.
The job's colour did nothing to the PDF while a plot style table was chosen, and the Plot dialog chooses
"monochrome" by default: the four PDFs of the sample (PLOT, and Print to PDF with no colour, monochrome and colour)
were the same 63,862 bytes. A colour the job names now picks the built-in table of that name for that one PDF
(colour: 63,916 bytes), a job that names none writes the page as PLOT does, and the Plot dialog's own settings are as
they were afterwards. And PRINT on a host without a Print dialog (the CadCraft-only SerenityOS window) said
"Printing is not available here" where it had opened the Plot dialog before: it is PLOT there again, as in the
reference, where PRINT is another name of PLOT. The dialog had no tests: 4 in `printdlg.rs`, 3 in the engine
(`tests/ser252_print.rs`). In the merge itself one nested `if` was collapsed for clippy. Gate: 164 test binaries,
1,945 passed. Open: the dialog sends nothing to a printer (the IPP slice), its presets live only as long as the
window, and the reference has no PRINT of its own, so the dialog is this port's design.
- 2026-12-12 SER251: the Print dialog: one print job, and Print to PDF. The port had no print job at all: `PLOT` wrote
a PDF, and the reference's Print… dialog and its printer box were listed as not done (docs/gaps.md S6a). The job model
is `cc-print` (L1), shaped after `craft-libs`' `craft-print` — the print dialog the Craft apps share so printing never
goes through the system's: copies (clamped 1-999 when sent), collation, duplex (off / long edge / short edge, unset =
the printer's), colour (colour / monochrome, unset = the printer's), the queue, the title, and named presets, with JSON
for both so a drawing or the person's settings can carry them. `studio/ui-egui/src/printdlg.rs` is the dialog over it:
copies, collate, duplex, colour and the preset row (save / apply / delete), every control a `print.*` command for the
CLI. `PRINT` is its own engine command now (it used to be an alias of `PLOT`), reaching the UI through
`Host::printer()`, so `PLOT` stays the plot dialog and its PDF and `PRINT` is the job. This slice writes the page
through the Plot dialog's own output - paper, area, scale and plot style are the drawing's page setup, so printing
never keeps a second set - in the job's colour; the IPP transport (chosen over a shim: `std::net`, once it is proven
on the target) reads the same `PrintJob` next. The classic `cadcraft-serenity` window does not draw the dialog yet:
its host answers `printer()` false and PRINT says printing is not available there.
- 2026-12-13 FP142: the 0.14.2 forward-port, a patch release (`docs/forward-port-0.14.2.md`). Hole notes (HOLENOTE,
THREADNOTE, CBORENOTE, CSINKNOTE, UPDATENOTES; FP142.10–15, FP142.40), the UNITS line about angles (FP142.20), Report
a problem in the PRO-cad1 title bar (FP142.30), the 353 new strings (FP142.1). The CadCraft-only window has the words
of the later releases (FP142.2) and takes typed answers as typed (FP142.16). Version 0.14.2 (FP142.90).
- 2026-12-12 FP14.97: the "Rust test version" chip is gone from the app bar and the start screen (owner's word that
day). SP.3 (2026-12-20): the remaining wording is gone too — the Start menu and Linux menu descriptions, the desktop
and browser window titles, NOTICE and the Cargo descriptions no longer say "Rust test version".
- 2026-12-21 ROADMAP-SP close-out: SP.3 landed (`5010b6f7`); SP.5 cleared the yanked crates and advisories
(`e102258a`, `c46ec674`); SP.6 made `platform::create_dir_all` follow a symlink to a folder and added its test
(`cb39250d`, `aa6f43ea`); SP.10's documentation names `getcadcraft/ports`, `serenity/` and `tools/port/release.sh`
(web repo); SP.12's fuzz smoke ran in the full `cargo xtask ci` on ws11a (2026-12-19); SP.18's label is recorded in
the README (0.15.0, chosen parts). Still open: SP.2, SP.4, SP.7, SP.8, SP.9, SP.11, SP.13, SP.14, SP.15 (remaining
small-window panels and the getrandom cross-build), SP.16 and SP.17.
- 2026-12-11 FP14.96: the PRO-cad1 layout in every app. Under PRO-cad1 (what the SerenityOS program starts with) a
DWG or DXF opened by any way in is opened for editing, so CadCraft always shows the layout's title bar and ribbon;
before, an opened file or the sample was shown read-only under the old app bar and only New drawing gave the layout.
The other seven apps get the layout's title bar and a row in its skin with a File button in place of the old app
bar; they have no ribbon tabs of their own yet. Seen in a SerenityOS guest for seven of the eight apps (not
TakeoffCraft). 1,890 tests pass. Open items: `docs/gaps.md`, "Against 0.14.0".
- 2026-12-11 REPO.1–REPO.11: the tree moved from `getcadcraft/cadcraft-rust` to `getcadcraft/ports`, under
`serenity/`, with its whole history (the same commits and authors); `cadcraft-rust` is archived with a pointer. The
crates are sorted into `studio/`, `apps/<app>/` and `lib/`; the port's build directory is `tools/port`. CI runs in
`serenity/`: on GitHub the gate passes every step now — `deny` is clean after SP.5 cleared the yanked crates and
advisories (RUSTSEC-2026-0620 accepted with its reason in `deny.toml`), the macOS `lib/platform` tests pass after SP.6,
and the fuzz smoke runs in the gate after SP.12; the Windows tests have still not finished a run (SP.7 open). The page's "Clone and run" is the flow run in a guest that day, and building the
package from a fresh clone on a set-up machine took 287 s.
- 2026-12-11 FP14: the 0.14.0 forward-port. CadCraft 0.14.0 was published that day; measured against 0.12.1 its
`app/` has 108 new top-level modules and 183 changed ones, and 2,384 new catalog strings (`docs/forward-port-0.14.0.md`).
Brought forward as slices with ported tests: drawing tools (READYOUTLINE, QRCODE, TCIRCLE, CHAMFERNOTE, BOXJOINT), layers
(LAYTRANS, LAYWALK, KINDLAYER, linetype files and -LINETYPE, filters inside filters), selection sets and CLEANUP,
dimensions (DIMBREAK at text, DIMREBUILD), files (the SVG reader and SVGIN, backup files), layouts and viewports (WIPEOUT, VPHIDE / VPSHOW, VPLAYER overrides, MODEL,
NEWLAYOUT), POLYGON Edge and Star, COPY Array / Measure / Divide, and their places on the toolbar, menus and ribbons.
Studio's start screen follows the 0.14.0 hub page (tiles with the version, What's new with the update status).
The commands ask on the command line; no new dialog or panel is built; the other seven apps are as they were. The
workspace version is 0.14.0. Open items: `docs/gaps.md`, "Against 0.14.0".
- 2026-12-08 SER250: the pages after the merge. Richard merged the port (`c3e90d07`, PR #2 at `84315eb`) and put
eight commits on top of it: the software-OpenGL spike (`softgl/`, Mesa 25.0.7 llvmpipe/softpipe, `cadcraft-egui` in a
LibGUI window), `RELEASE.md` and `release.sh`, the PRO-cad1 ribbon work, and `f0a33d07`, which replaced the product's
libc fork with the published 0.2.191 plus a SerenityOS module **in the tree** (`tools/port/vendor/libc`,
`SERENITY.md`). Several of this port's pages still described the fork, so they now say what the tree does:
`provision/inputs.env` names `tools/port/vendor/libc` (nothing is fetched for the product's libc any more),
`provision/README.md`'s "two libc pins" became "the two libcs" with only the toolchain's pin remote, and `RUST-STD.md`'s
"what our fork is not" became the history of why that fork existed and what replaced it. `STATUS.md` gained the second
frontend (the egui window on libOSMesa), so the handoff note is not silently one frontend short. The two crates the
spike vendored never declared the port's target in their check-cfg, so a host build printed seven `unexpected cfg
condition value` warnings (the class fixed for getrandom in SER244): `tools/port/vendor/{libc,libloading}/Cargo.toml`
now allow `target_os = "serenity"`. Also recorded for whoever hits it: a host `cargo check` can panic with `invalid enum
variant tag while decoding `Edition`, expected 0..5, actual 111` after a rustc crash - that is a corrupt `.rmeta` under
`target/`, cured by deleting it (`cargo clean -p`, or `target/debug` wholesale), not a source error. Verified:
`cargo check --workspace` clean after that clean, and `tools/port/build.sh check` builds all thirteen target crates
for `x86_64-unknown-serenity` against the vendored libc; the seven check-cfg warnings are gone, and the only warnings
left in those builds are third-party (`getrandom`'s deprecated `libc::INT_MAX`, `wgpu-core`'s unfulfilled `expect`) or
upstream's unused dependencies in `cc-cad`/`cc-drawing`/`cc-io-dwg`.
- 2026-12-07 SER249: Jakt is part of the distribution, so it is provisioned rather than disabled. This checkout
writes five userland files in Jakt (`Weather`'s four and `hello-world`), and `Meta/CMake/jakt.cmake` does not fail
without the compiler - it forces `ENABLE_JAKT` off, and the image is built without them. This machine's image had been
built that way (`ENABLE_JAKT:BOOL=OFF`), which is how the review's point landed. The causes were all in the
system-LLVM substitution: (1) the jakt C++ interop probe compiles `<new>` through `${TOOLCHAIN_PATH}/clang++`, which
on this host was a symlink to LLVM's driver, and outside `CMAKE_CXX_FLAGS` it saw neither the patched libc++ headers
nor `-D__serenity__` ("No thread API") - and the probe's error text, newlines included, ended up inside the generated
ninja command and broke build.ninja; (2) the driver wrappers carried no `--sysroot`, so a target compile fell through
to the host's `/usr/include` (glibc's `bits/floatn.h`); (3) jakt's generated objects and support libraries were
compiled without PIC; (4) jakt-created executables do not go through `serenity_bin`, so clang handed their link to g++
(`__libc_start_main`). Fixes: `serenity-host.sh` writes both compiler names as wrappers carrying `--target`,
`-D__serenity__=1`, `-fPIC`, `--sysroot` and the patched headers; `provision/make-jakt.sh` runs the tree's own
`Toolchain/BuildJakt.sh` (pinned Jakt commit) with the toolchain's bin on PATH and a same-inode `install` shim
(`provision/bin/install`) for the sysroot's symlinked headers, and checks the target `libjakt_{main,runtime}_*.a`; 
`build-os.sh` passes `-DENABLE_JAKT=ON` and exits 3 if the cache still says OFF; `patch-serenity.sh` gained a seventh
edit giving jakt-created executables the same start files and runtimes as `serenity_bin`. Verified: reconfigure reports
`ENABLE_JAKT=ON`, jakt builds its target runtime, `Weather` (1 059 784 bytes) and `hello-world` (121 520) build, install
to `Root/bin`, and appear in a freshly built image (`/bin/Weather`, `/bin/hello-world`); `provision/check.sh` is green.
- 2026-12-07 SER248: the environment the scripts assume, shipped as scripts. A review of the PR listed every input
that existed only on this machine: the patched Rust toolchain (`RUST-STD.md` said to make the alias and gave no
steps), the SerenityOS commit (unpinned), the hand-made host clang tree, the LibGfx painter patch (applied by hand,
no script), the libc++ headers with a hand edit to `__config`, `libc++abi.a` (a cmake recipe in prose),
compiler-rt builtins (no recipe), `unwind.o`, the gcc wrapper, and the kernel. `tools/port/provision/` answers
each: `inputs.env` pins every version (`nightly-2026-11-07`, whose rustc is `1.101.0-nightly c980177d8` dated
2026-11-06; std's libc `ADKaster/rust-libc` @ `29368b4`; the product's `erkinalp/rust-libc` @ `6f50cb95`;
SerenityOS `e70c5343`; LLVM 21.1.8), `check.sh` names each piece and the script that creates it, and the scripts
do the work: `toolchain/make-toolchain.sh` (stock nightly + `toolchain/library.patch`, the exact 27-file delta -
extracted by diffing the install against a pristine nightly and verified by re-applying it and matching),
`serenity-host.sh` (the LLVM-21 toolchain directory: 140 tool links + the two driver wrappers),
`patch-serenity.sh` (now all six OS edits, the painter patch included, idempotent), `cxx/make-cxx-runtime.sh`
(libc++ headers + `cxx/__config.patch`, compiler-rt builtins, libc++abi, `unwind.o`, the linker wrapper), and the
existing `build-os.sh`/`make-image.sh` for kernel and image. Two machine paths died with it: the toolchain patch
pinned std's libc to `path = "…/libc-main"` and now pins the public rev, and `link/x86_64-serenity-gcc` no longer
hardcodes `$HOME`. Verified by running the scripts, not by reading them: `make-cxx-runtime.sh` built all five
artefacts in a scratch tree, `make-toolchain.sh` built an independent second toolchain from the patch (same rustc
version, patched library), `serenity-host.sh` reproduced the 140-link + 2-wrapper directory, and `check.sh` reports
the machine provisioned. Also corrected: STATUS claimed the build tree has no linked `Kernel`; it does
(`Build/x86_64clang/Kernel/Kernel`, byte-identical to the copy the gate booted), and `run-tests.sh` finds it by
default.
- 2026-12-06 SER247: the in-guest gate is green on the `std` tree - the run that could not be made all day. Both suites
were built from this tree for `x86_64-unknown-serenity`, the image was rebuilt, booted, and the logs read back:
`cc-serenity-gui` **75/75**, `cadcraft-serenity` **117/117**, both exit 0 ([os-tests.png](tools/port/os-tests.png)).
Matching the pre-SER243 numbers is the point: the series changed the build (std, `thread_local!`, std collections) and
not the behaviour. The window was then built, packaged and installed the way a user gets it (`package.sh`,
`install-into-image.sh` into a copy of a system image), booted with no arguments, and screenshotted: e2e **PASS**, 6765
canvas pixels, the frame not a bare desktop, chrome + both docks + the *Start drawing* panel, and `CadCraft 0.12.1` in
the status row ([os-start.png](tools/port/os-start.png)). Two environment fixes were needed first, neither in the
code: `/tmp` is a 31 GB tmpfs that holds `target/` through a symlink and had filled to 100 % (cleared by deleting build
artifacts; the "No space left on device" and a share of the random rustc crashes). Both boots used the build tree's own
`Build/x86_64clang/Kernel/Kernel`, which turned out to be there — an earlier listing had been cut off, and the copy
staged for the boot was byte-identical to it. Cost on this box: the suites' build took two attempts
(a SIGSEGV in `cc-io-cad` for the target), the window's ten (an ICE or SIGSEGV in a different *host* crate each time,
because freeing the tmpfs had deleted the host artifacts the pinned toolchain had to rebuild). Host-side evidence from
the same tree stands: `cargo test --workspace --locked` 1597 passed, 0 failed; `fmt` clean; thirteen target crates build.
- 2026-12-06 SER246: `hashbrown` is gone, and the collections are upstream's again. The port had swapped
`std::collections` for `hashbrown` when the target had no `std` (hashbrown works in `core`+`alloc`); with `std` built
for the target that reason was void, and the dependency was the port's, not upstream's - `apps/cadcraft/cad/src/omap.rs` and
`cc-io-dwg`'s GUID seeder use `std::collections::HashMap` and `std::collections::hash_map::RandomState` upstream, and
now do here again (`omap.rs` is byte-identical to upstream's, allow and all). 92 `.rs` files, 14 manifests and 14 lock
edges; the workspace's own hashers (`cc_m3d::omap::{Fx, IdHasher}`, Fibonacci/Fx mixing for ids that are never
attacker-chosen) are untouched. Restoring std restores the default hasher too: SipHash, randomly keyed, for the maps
keyed by names read from files - `hashbrown`'s foldhash is faster but not collision-resistant, so a crafted drawing
could flood a table. This was a type change, not an optimisation: Rust's nominal typing meant all 92 files had to move
together (no per-call conversions, because the types are upstream's again rather than adapted to it), and SipHash does
more work per lookup than foldhash - no benchmark was possible on this machine (the CLI's `bench` paths do not build
here), so the change is justified by the smaller diff and the DoS resistance, not by a measured win. Verified:
`cargo check --workspace` clean; `cargo test --workspace --locked` 1597 passed, 0 failed; `cargo fmt --check` clean;
the thirteen crates of `verify.sh`'s target set build for `x86_64-unknown-serenity`.
- 2026-12-06 SER245: the `std`-era shims are gone, and what is left is only the parallelism. Four
`cfg(target_os = "serenity")` statics stood in for `thread_local!` (`cc-lang`'s `PINNED_ATOMIC`, `cc-m3d`'s
`PLAIN_TRIS` and `UID_N`, `cc-io-dwg`'s `LOST`), `cc-io-dwg`'s phase lines went out through `cc_platform::eprint`
instead of `eprintln!`, and `cc-part`'s two `Rc`-holding caches were switched off - all workarounds for a target
without `std`. `cc-part`'s `i18n` `HOST` had already become a plain `thread_local!` on every target in SER243, which
is the proof that the mechanism works there, so each site now has one implementation like the host and the caches are
on (a memo: same results, less work). Kept, because they are about parallelism rather than a missing feature: the
Rayon gates (`cc-cad-geom`'s walks, `cc-io-dwg`'s decode, `cc-io-skp`'s joins, `cc-io-cad`'s page deflate,
`cc-engine`'s publish) and `cc-io-dwg`'s inline record free, since the target is still single-threaded and its thread
layer is not exercised. The same sweep found more of that residue: five crates still named `cc-geom`, which the port
added only for `FloatExt` (`cc-m3d`, `cc-manifold`, `cc-part`, `cc-takeoff`, `cc-io-m3d`) - gone; and `cc-cad-geom`'s
`WALK_PAR_MIN` and `par_map_mut`'s `parallel` are dead on the target because the Rayon branch is gated off there -
one `cfg`, one `cfg_attr`. Seven unused internal dependencies predate the port and are left alone (`cc-drawing`'s
`cc-geom`, `cc-engine`'s `cc-tools`, `cc-io-dwg`'s `cc-geom`, `cc-io-m3d`'s `cc-lang`, `cc-m3d-tools`' `cc-lang`,
`cc-render`'s and `cc-tools`' `cc-geom`), as are four that upstream's own manifests carry and the pinned cargo flags
on a target build (`cc-cad`'s `serde`, `cc-drawing`'s `cc-geom`/`serde_json`, `cc-io-dwg`'s `thiserror`): that is the
maintainer's call, not the port's. Verified: host `cargo check` clean; suites green (44 tests over `cc-lang`, `cc-m3d`,
`cc-part`; 43 over `cc-io-dwg`; 163 over `cc-m3d`, `cc-io-m3d`, `cc-manifold`, `cc-takeoff`, `cc-part` after the
dependency pruning); `cargo fmt --check` clean; and all thirteen crates of `verify.sh`'s target set build for
`x86_64-unknown-serenity`, leaving no warning from port code (the toolchain here SIGSEGVs at random, so each check
that passed did so on a retry).
- 2026-12-06 SER244: the review pass over the migration. Sweeping the tree for claims SER243 made false found ten code
comments and four manifest comments still asserting that SerenityOS has no `std` (or that a shim existed only for
that reason: `cc-lang`'s `PINNED_ATOMIC`, `cc-m3d`'s `PLAIN_TRIS`/`UID_N`, `cc-io-dwg`'s `LOST` and phase lines,
`cc-part`'s `i18n` `HOST` and the two disabled caches, `cc-platform`'s and `serenity-sys`'s module docs, the `no_std`
smoke probe's header), plus the README's `once_cell`/`spin` and SMP rows and four manifest rationales ("moved here by
the no-stdify pass", "on SerenityOS"). Each now states what the code does and why it is still acceptable, and names
the cleanup the migration unblocked instead of claiming a constraint that no longer holds. Also: `apps/partcraft/part` emitted
two `unnecessary parentheses around closure body` warnings from the `once_cell` -> `OnceLock` swap
(`shapes_parts.rs`, `stdparts.rs`), now gone; and this entry corrects SER243's gate line, which credited the in-guest
numbers to a run that could not be repeated (they are the pre-migration run's). Verified after the edits: `cargo check`
clean on each touched crate (`cc-part` after a retry), `cargo test -p cc-part` green, `cargo fmt --check` clean. The
full-workspace check passed on an earlier attempt and then crashed four times running, a SIGSEGV in a different crate
each time, so the per-crate checks are what stands behind this entry.
- 2026-12-06 SER243: the `no_std` scaffolding is gone. `std` is what the port uses - the toolchain carries it and
`-Zbuild-std=std` builds it - so the pre-std apparatus had no consumer: 14 `#![cfg_attr(... no_std)]` attributes, 15
`__prelude` modules re-creating the `std` prelude, the 273 module imports that pulled them in, `cc_geom::FloatExt` over
`libm` for the `f64` methods `std` provides, and `no-stdify.py`. It was also half-rotted: five of the fourteen crates
called `std`'s inherent `f64` methods anyway, so the `core`+`alloc` path failed on them. Removed from the tree and
from the branch's history, so the port reads as one `std` codebase: 276 files, -834/+205 lines. `tools/port/build.sh`
now builds any crate for the target in the shipped configuration instead of `core`+`alloc`, `engine-smoke` is a `std`
staticlib, and the README's pre-std chapter is a short history. Verified after the change: `cargo check --workspace`
clean, `cargo fmt --check` clean, and the touched crates' host suites 189 passed. The in-guest gate could not be re-run
on this machine - `run-tests.sh` never got through its build in 12 attempts, a SIGSEGV in a different crate each time -
so its last green run (75/75, 117/117) predates SER243; PR #2 says the same.
Also fixed on the way: `cadcraft-cli` did not compile at all (its `PlotOpts` literal was missing the `style` field).
- 2026-12-06 SER242: the no_std story told as it is. Fourteen crates declare `no_std` for the target; what that
removes is the `std` prelude, not `std` itself. Measured: eight of them also build with `-Zbuild-std=core,alloc` alone
(cc-geom, cc-lang, cc-drawing, cc-m3d, cc-manifold, cc-takeoff, cc-io-m3d, cc-platform) and five (cc-cad, cc-cad-geom,
cc-part, cc-gcons, cc-io-dwg) still call `f64`'s `std`-provided methods - about 560 sites - which resolve only because
the window's build links `std`, so the core+alloc path failed on them. `tools/port/verify.sh` was still the pre-std
check and failed; it now checks the property that holds (those eight), builds the window in the shipped configuration and
runs the host suites, and says where the real gate lives (`run-tests.sh`, `e2e.py`). `build.sh`'s usage line and flags,
`no-stdify.py`'s header and the README's pre-std chapter and Rayon rows are corrected. `verify.sh`: PORT CHECK OK.
- 2026-12-06 SER241: the tree a stranger receives. Three files carried this machine into a published repo: `Cargo.toml`'s
`[patch.crates-io] libc` named one machine's directory (now the fork by rev,
`github.com/erkinalp/rust-libc` at 6f50cb95, so `Cargo.lock` pins it and a clone builds), and the two build scripts fell back to
`HOME` or else a hardcoded home directory (now `HOME` or a message that says to set `SERENITY_ROOT`). Removed from the tree and from
history: `tools/port/__pycache__/qmp_type.cpython-314.pyc`, the eleven `tools/port/reports/` build logs, and
`docs/progress.md` (the per-session transcript; `ROADMAP.md` keeps the short version). `.gitignore` now covers all three so they
cannot come back. Measured after: the app suite 117/117 on the host, the cross build against the published libc rev builds the
window binary, and a clone of the repo resolves and checks without any path from this machine.
- 2026-12-06 SER240: the port is handed over in a state someone else can pick up. `tools/port/build-gui.sh` still built with the shared `serenity-std` alias, so on a machine where another Serenity port has repointed it the first command in the README compiled against a std this port does not support - it now resolves `serenity-std-cadcraft` -> `serenity-std-101` -> the shared alias like `run-tests.sh` does, takes `TOOLCHAIN=`, and sets `CARGO_PROFILE_DEV_DEBUG=0` (without it the target rebuild drags the std build that crashes rustc here). Verified: `build-gui.sh` prints `toolchain serenity-std-cadcraft`, builds and reports the binary. `tools/port/STATUS.md` was rewritten from the rung-2 note to the current state: 0.12.1 parity, the two suites green in the guest (75/75, 117/117), what is left ranked (S5b's carriage, the records that do not travel, the unported reference surfaces, the classic bar's ribbon-only gap, the desktop's missing visual pass), the two build traps (the alias, the corrupt rlib) and the ABI facts worth knowing before touching the shim.
- 2026-12-06 SER239: the version a person sees is **0.12.1**, not the 0.8.2 the port started from. The workspace was still `0.0.1`, so the surfaces disagreed: the SerenityOS status row printed `CadCraft 0.8.2`, the desktop About printed the crate version on its name line and a hardcoded 0.12.1 on the edition line, and its report diagnostics said 0.0.1. `Cargo.toml` is now `0.12.1` and every surface reads `env!("CARGO_PKG_VERSION")` - one version, no second literal. Also the clippy gate's last warnings are cleared, which it needed before it could pass with `-D warnings`: two test-only items in the Serenity app (`serenity_lang`, `Session::presentation`) are silenced for exactly the non-test build, the classic tool-row test's unused index is `_`, and `cc-ui-egui`'s test modules no longer trip `field_reassign_with_default`, `bool_assert_comparison` or `items_after_test_module` (the tour's tests moved to the end of the file). Green: `cc-ui-egui --lib` 379/1 ignored, `cc-serenity-gui --lib` 75, `cadcraft-serenity` 117, clippy `-D warnings` clean on the changed crates, in-guest gate gui 75/75 + app 117/117, e2e PASS with `CadCraft 0.12.1` in the status row (tools/port/os-start.png).
- 2026-12-06 SER238: the app launched with **no drawing** now starts one, so the window comes up the way a person sees it - the chrome's bands (menu bar, tool rows, both docks, sheet tabs, command line, status row) round the canvas and the *Start drawing* panel. Before this, the no-argument path fell through to the demo viewer, which has no document and draws no bands at all (`lib.rs`: "the bare viewer keeps its own status strip"), so `e2e.py` launching `/bin/cadcraft-serenity` with no arguments screenshotted a *correct* build and it looked as if S8b had stopped painting the bands; the viewer is now `--demo`. One new test paints a fresh session and asserts the menu band (22 px) and the status band (18 px) are face-coloured, so a band that stops painting fails a test rather than a screenshot. Verified on the target: `/bin/cadcraft-serenity` with no arguments, e2e PASS, 6 765 canvas pixels (tools/port/os-start.png).
- 2026-12-06 SER235: the forward-port is complete and the in-guest gate is green (gui 75/75, app 116/116). The last real defect was target-only: S4b's automatic-break hook called `Box::new` with no `alloc` import in `apps/cadcraft/cad/src/dimassoc.rs`, which the host build never saw because std is linked there - the gate caught it once the machine let a build finish. All ten slices (S1-S10) are in, with CHANGELOG and About attribution.
- 2026-12-05 SER234: `run-tests.sh` takes the toolchain from `TOOLCHAIN` (default `serenity-std`), and the experiment it made possible rules the toolchain out: the stock `nightly-2026-11-07` is the same rustc (`1.101.0-nightly c980177d8`) with `rust-src`, and it dies in the same place — SIGSEGV compiling `core` under `-Zbuild-std`. The remaining suspect for the gate is the box's memory path under that workload, not the toolchain install.
- 2026-12-05 SER229/230/231: 0.12.1 S8c, the "I'm new…" guided tour. `studio/ui-egui/src/tour.rs` is the reference devshell's five-step `app-newhere.js` (Welcome, The eight apps, Settings, Help and information, You're set): the pure model (task picker and suggested app, 1-based progress, start/open/back/next/finish/skip/close, the Settings/About aside and resume, the 3.5 s one-time offer) writes S8a's one `Hidden::newhere` flag, so the "Messages you hid" list's Show again brings the offer back; the overlay is a bottom-right card that steps round a 4 px ring on the app name, the Settings gear and the Help button, in both the ribbon and classic presentations, with Enter/Right/Left/Esc and the pointer, and `Modals::tour` keeps typing away from it; it opens from Help › I'm new…, the start screen, the first-run offer and Settings › CadCraft › First-drawing tour (with `cad.tour_auto`); all words are 0.12.1's `shell.newhere.*` / `set.tour*` in the overlay. 13 tour tests + 1 cadset test: `cc-ui-egui --lib` 379 passed / 1 ignored, `lang_keys` 3/3, clippy and fmt clean. Not done: `app/tour.js` (the six-step first-drawing toast) is a different tour and stays unported, the Help-step rows whose targets this window lacks, the apps step's Open links, a global `cc-tours` switch, the start card itself, a pulsing ring and a GUI harness; see docs/gaps.md.

- 2026-12-05 SER227: 0.12.1 S8b, the classic workspace. The command data every presentation draws moved to the pure `studio/ribbon` (`cc-ribbon`) and `cc-ui-egui::ribbon` re-exports it, so no caller changed and the two frontends cannot drift apart; a persisted `CadSet::presentation` (classic / ribbon, Settings > Layout, kept with the other prefs) picks the presentation; the classic mode draws one text menu title per toolbar group over docked toolbar rows from the same data, with the Toolbar rows setting (Wrap / 2 rows / 1 row) packing the dock; tear-off makes a group's title its grip and floats the group inside the window (clamped on every drag and resize, x docks it again); and the SerenityOS window opens in the classic workspace with the ribbon one setting away (`--presentation classic|ribbon`). 15 workspace model tests + 1 cadset test: `cc-ui-egui --lib` 365, `lang_keys` 3, `cadcraft-serenity` 116, all green; clippy and fmt clean.
- 2026-12-05 SER218/219/220/221/222: 0.12.1 S8a, the interface behaviours. Typing anywhere (the reference's focus rules; a printable key goes to the command line unless a dialog or another field owns the keyboard, Enter/Space submit, Esc cancels) with a pure 7-test state machine; two-stage tooltips (120 ms name, 900 ms help), `app-popfit.js`'s placement, the "the menus do not fit" measurement and question (Yes puts the toolbar on one row), 0.12.1's `set.full_screen` crosshair and the edge-to-edge switch; units once on import (name/size keys, the 300-file memory, stated/remembered/ask, Cancel closes the drawing just read); layout scope (This app / Every app), Toolbar rows, the General and CadCraft section orders, the hardware report preview (this machine's OS/arch/cores/memory in the reference's payload shape; nothing sent) and the one "Don't show this again" list (start card, other apps, "I'm new", the fit question) with Show again; Problems v2 (the reference's model and caps, the audit/font/reader findings, accept with a reason where needed, fixes as one ERASE undo step, the report) and About › Report a problem with the owner's attribution; the selection-cycling list at the pointer (Tab/arrows/Enter/Esc, hover outlined; `UiHost::pick_all`/`selection_cycling` now answer), the BPARAMS manager and the `dim.atxt` Properties row. 50 new pure-model tests; `cc-ui-egui --lib` 349 passed / 1 ignored and `lang_keys` 3/3; clippy clean, fmt clean. Not done: keylayout's non-Latin remapping, PICKSTYLE/groups, tear-off, the tour, xref findings in Problems, reference-value edits in BPARAMS, screenshots in About and sending a report; see docs/gaps.md.
- 2026-12-05 SER213-SER217: 0.12.1 S6b, the plotting window: the Plot dialog in the reference's field order over `pagesetup`, the page-setup manager with custom paper, the preview as the vector display list through the plot style table, `PLOT` starting from the current setup, and a multi-sheet PDF with per-sheet paper, bookmarks and style table; plus the S6a rename bug fix and the last pre-existing lint (`LayerFiltersUi` derives Default). `cc-ui-egui` 298 lib + `lang_keys` 3, `pagesetup` 8, `plot` 12 green; clippy clean; fmt clean.
- 2026-12-05 SER213-SER216: 0.12.1 S6b, the plotting window. `studio/ui-egui/src/plotdlg.rs` is `plot-ui.js` +
  `pagesetup-ui.js`: the Plot dialog's fields in the reference's order (the sheet note, the page setup row with the
  named picker / Update / Manage… / Save as new, area and Pick, the standard and custom papers, orientation, scale, the
  plot style table, line weight, pictures, centre and offset), the style picker replacing the ink switch, and the
  preview; the page setup manager with its list, Set current / New / Modify / Rename / Delete, the full form, the custom
  paper entry with margins and the reference's messages. Each drawing change is one undo step through `plot.setup.*` /
  `plot.ps.*`; `PLOT` starts from the current page setup; `model_sheet_opts` gives the model sheet the setup's paper,
  margins and offset. The preview draws the display list through the chosen table (paper and shadow, clip, fills and
  strokes with alpha, points, text masks, text at its height with alignment, line spacing and rotation) through the
  pure `preview_fit`/`preview_map`. All sheets in one PDF uses `to_pdf_pages` directly: each sheet's own paper and
  orientation, its own plot style table, a bookmark each. A genuine S6a bug is fixed: `pagesetup::upsert` remaps the
  sheet map on a rename. The catalog also gained the keys earlier slices printed that `lang_keys` found missing.
  `cc-ui-egui --lib` 298 passed, 0 failed, 1 ignored (14 plot-dialog tests); `cc-io-cad` pagesetup 8/8; `lang_keys`
  3/3; clippy clean on the new code (one pre-existing `derivable_impls` warning remains in `layerfilters_ui.rs`).
  Not done: the plot style table editor, `.ctb`/`.stb` writing and the manager's Import, PNG/SVG/Print…, pictures in
  the preview, a text's width factor and oblique, and the other programs' plot settings; see docs/gaps.md.
- 2026-12-05 SER212: S5b's APPID part now covers DWG too - the writer puts a drawing's registered applications in its APPID table and the importer reads them back into `meta.regapps`, tested over every DWG version. `cc-io-cad` 45 + 10 + 6 + 6 + 8 + 12 + 9 + 5 green, clippy clean.
- 2026-12-05 SER206, SER207, SER210: 0.12.1 S7, parametric blocks. `cc_cad::blockparams` is `blockparams.js` + `paramblock.js`'s model — named parameters with kinds and value sets, visibility parameters and their states, actions, grips, size tables, `k` and a reference's own values — with every cap and cleaning rule, and `cc_cad::expr` is the formula language at L1 (the `cc-part` port is L2 and depends on `cc-cad`). `cc_cad_geom::blockparams` applies the actions (stretch, move, rotate, scale, mirror, array, polar array, set, label, show) and gives the grips; `cc_cad_geom::blockmatch` is `blockmatch.js`'s matching rule (`same_entity`, `find_repeats`, `decompose`). `BPARAMS`/`-BPARAMS` and `PBLOCK` carry the reference's prompts, defaults and messages, and the record travels in `CADCRAFT_BPARAMS` (`CCBPR:` pieces) through DXF R12/2000 and every DWG version. 33 new tests; `cc-cad` 65 + 11, `cc-cad-geom` 49 + 11 + 2, `cc-engine` 55 + 88, `cc-io-cad` 45 + 70 green, clippy clean (a fresh `cc-engine` test build needed `RUST_MIN_STACK=536870912`: rustc SIGSEGVed in LLVM bitcode parsing below that). Not done: the Parameters panel, grip handles and Properties › Custom rows, PBEXPORT, BCONVERT/BSEARCH and blockcopy's file form; see docs/gaps.md.
- 2026-12-05 SER202-SER204: 0.12.1 S6a, plotting round 2. `cc_io_cad::pagesetup` is `pagesetup.js` — the named page setup record, its cleaning and caps (200/100), upsert/rename/copy, `paperFor`'s portrait margin rotation and `sheetOptions` — travelling in the drawing's own `CADCRAFT_PAGESETUPS` block (`CCPAGESETUPS:` pieces) through DXF R12/2000 and every DWG version; the carriage fix also makes a space inside any record's payload survive a DXF read (`\u0020`). `cc_io_cad::plotstyle` is `plotstyle.js` + `stb.js` + `ctb.js`: colour and named plot style tables, cleaning and reserved built-ins, `aciOf`, `applyPen` (colour, gray, screen, snapped lineweight, cap/join), `styleOf` with the reference's Normal fallback, and reading real `.ctb`/`.stb` bytes (the reference's own test tables are committed). `display_list_with` prints with the table's pens and tracks each object's layer and named style (`WalkOut::layer`/`style`); layer `pstyle` now survives `Doc::load`. The PDF writer puts each drawing layer in its own optional-content group when a sheet uses two or more (PDF 1.5, catalog `/OCProperties`, per-page `/Properties`, `/OC /OCn BDC … EMC`), writes pen cap/join, keeps text real Helvetica, and its page size/orientation and multi-page bookmarks are tested. `PAGESETUP` (PSETUP) and `PLOTSTYLES` (STYLESMANAGER, PSTABLES) are registered with host hooks and the reference's lines. 25 new tests (8 page setups, 9 plot styles, 6 plot/PDF, 2 engine); `cc-io-cad` 45 unit + 69 integration and `cc-engine` 55 + 82 green, clippy clean. Not done: the dialogs and PLOT's page-setup row, PLOTSETTINGS objects and LAYOUT plot-settings for other programs, `.ctb`/`.stb` writing, and pen linetype/fill application; see docs/gaps.md.
- 2026-12-05 SER198-SER200: 0.12.1 S10, files round 2. `cc_io_cad::etransmit` packs a drawing, its linked drawings, pictures, underlays, fonts and plot style tables into one zip with relative paths and the reference report (`SER198`); `cc_io_cad::{geojson,shapefile,gis_import}` read GeoJSON and shapefiles into points, polylines and area rings with the attributes as `CCGIS` xdata or block attributes, applied as one undo step (`SER199`); the saved view travels in the `*Active` VPORT record (centre 12/22, height 40, sheets as `SHEETVIEW:cx|cy|h|name` xdata) through DXF R12/2000 and every DWG version, and `cc_engine::{savedview,foreign_lock}` apply the open-view policy and judge the `.dwl`/`.dwl2` pair (`SER200`). 39 new tests (13 pack, 10 GIS, 16 view/locks); `cc-io-cad` 45 unit + 46 integration and `cc-engine` 55 + 80 green, clippy clean. Not done: the ETRANSMIT/GISIMPORT dialogs (host hooks only), `.cclock`/WHOHAS, the window's sheet views, real CRS transformation, and the pack's folder picker; see docs/gaps.md.
- 2026-12-05 SER196: S5b's first part - a drawing's registered application names (REGAPP) travel in the DXF APPID table and come back in `doc.meta.regapps`, for R12 and 2000, even when no object uses them; one round-trip test. DWG still writes only CADCRAFT there.
- 2026-12-05 SER208: 0.12.1 S4b's automatic break gaps are not a snapshot, as `dims-assoc.js` has them: `cc_cad::dimassoc`'s change hook takes an `AutoBreakHook`, `cc_cad_geom::dimbreak::refresh_auto_breaks` re-runs `breakCuts` for every `brk.auto` dimension on each change (bounds culling, the reference's 4 000 000 dimension × object cap, the record's `gap` and hand cuts kept, an update only when the gaps changed) and `Engine::new` installs it, so a MOVE takes the gaps with it in its own undo step. 1 geometry and 1 end-to-end test. `cargo test -p cc-cad -p cc-cad-geom -p cc-engine`: cc-cad 65 + 11, cc-cad-geom 49 + 11 + 2, cc-engine 55 + 83 green.
- 2026-12-05 SER194/SER195: 0.12.1 S4b closes the dimension slice: `DIMSPACE`, `DIMJOGGED`, `DIMBREAK` (auto and manual, and removing the gaps), the decimal-comma input rule and angular text placement, over the geometry model in `cc-cad-geom` (spacing, jog, break, comma). 16 geometry tests + 6 end-to-end; cc-cad-geom 37+11+2, cc-engine 47+44+14+7+5+4 green after the box was rebooted.
- 2026-12-05 SER187-SER189, SER191: 0.12.1 S4a, associative dimensions and the dimension text grip (DIMTEDIT). `cc_cad::dimassoc` is `dims-assoc.js` (the object's `CADCRAFT_DSRC` token, the `assoc` record, `hostAt`'s hair, `reassociate`/`disassociate`, and the update rules for move / hand-moved point / erase / copy / radial, run inside `Doc::change` so a follow is part of the move's undo step); `DIMREASSOCIATE` (DRE), `DIMDISASSOCIATE` (DDA) and `DIMTEDIT` (DIMTED) carry the reference's prompts and lines, and `dimtext-grip.js` gives the geometry `tp` (text drawn on it, line whole), `dim_line_points`, the `tp` grip and `grip_move`; a kind-less dimension a file carries is not offered to the commands, as the reference's `isDim` requires. 14 + 4 unit and 5 end-to-end tests; `cargo test -p cc-cad -p cc-cad-geom -p cc-engine` 212 green. Not done: plan2d wall ties, DIMBREAK / DIMSPACE / DIMJOGGED (S4b), the `CCDIMX` file carry and the Properties switch.
- 2026-12-05 SER185/SER186: selection cycling re-landed then reverted again - the Serenity target build cannot compile `cc-engine` with it (rustc SIGSEGV, with and without the stack override), so the code stays host-tested and parked rather than reddening the gate. The gate itself is green on the tree without it (73/73 + 115/115).
- 2026-12-05 SER184/SER191: 0.12.1 S9: `cc_cad::xdata` (the extended-data store, name rules, the reference's measure and caps; 10 tests) and `XDLIST` / `XDATA` / `REGAPP` with the reference's exact lines, keyword sets, defaults and refusals (5 end to end, one a DXF R12 round trip) — checked by running `xdata.js`/`xdata-cmd.js` under node. cc-cad 37 + 11, cc-engine 47 + 32 + 14 + 7 + 5 + 3 green. Open: registered names in files, the LISP `-3` side, and the panel (0.12.1 has none); see docs/gaps.md.
- 2026-12-04 SER179: 0.12.1 S5, DXF versions. `dxfver` (the AC1015–AC1032 table and each release's header variables), `dxf-binary` (binary DXF both ways: wide and 1-byte-code groups, exact doubles, UTF-8 from 2007, cut files), and `dxf-keep` (what an opened file holds that the port does not model: unhandled entities, objects, CLASS records, tables and header variables, kept with their handles and owners through a save; records newer than the version saved or with a gone owner dropped). `write_dxf_version(doc, version, binary)` saves 2004/2007/2010/2013/2018 as text or binary; `read_dxf` stores the keep in `doc.meta.dxfKeep` and `import_bytes` opens a binary DXF. 17 unit + 9 integration tests; `cc-io-cad` 31 + 9 + 6 + 5 + 9 green, clippy clean.
- 2026-12-04 SER181: S5 follow-up from review: a raw NUL in a DXF string is no longer substituted with a space when writing binary DXF (silent data loss); it is written as `\U+0000`, the text form's own escape, so the value reads back unchanged. 1 unit + 1 integration test through text and binary saves; `cc-io-cad` 32 + 10 + 6 + 5 + 9 green, clippy clean.
- 2026-12-04 SER175: 0.12.1 S3's prompt: `WP`/`CP` at every "Select objects" - corners until Enter, `U` undoes one, three points at least, the lasso's own tests, and the polygon kept as a `SelWin::Poly` for STRETCH. The earlier attempt looked like a broken hit test; it was the test polygon's edge running through the line's start, which a window selection correctly refuses. Engine suite 45 + 27 + 14 + 7 + 5 + 4 + 3 green.
- 2026-12-04 SER173: 0.12.1 S3's model: `cc_engine::selectpoly` - `polyKind`/`polyHits` for WP and CP polygons (through the lasso's own hit test, as the reference does), and the selection-cycling rows and step. 4 tests, `cc-engine --lib` 45 green. The prompt loop and the list at the pointer follow.
- 2026-12-04 SER172: 0.12.1 S2's window half: the Layers panel has the filter bar (`layerfilters-ui.js`) - the drop-down that narrows the layer list, the rule form (name, names, colour, linetype, four Any/Yes/No switches) typing the `LAYERFILTER` prompts so each save is one undo step, and the match count. `cc-ui-egui --lib` 284 green, `lang_keys` 3/3. S2 is complete; next is S3, selection upgrades.
- 2026-12-04 SER168-SER170: 0.12.1 S2's engine side. `cc_cad::layerfilters` (rules, the glob pattern list, matching, save/delete/rename in `doc.meta.layerFilters`, the filter in use), `LAYERFILTER`/`-LAYERFILTER` on the command line, and the payload module generalised into a table of 0.12.1's own records so layer filters travel in DXF R12/2000 and every DWG version (`CADCRAFT_LAYERFILTERS`). 6 + 2 + 1 new tests; `cc-cad`, `cc-engine` and `cc-io-cad` suites green, and the in-guest Serenity suites are back to 73/73 + 115/115.
- 2026-12-04 SER165/SER166: 0.12.1 S1 closes. The window's catalogs carry 0.12.1's `layerstate.*` strings (overlay over the frozen 0.5 files; the Serenity app embeds the same pair), and the Layers panel has the layer-states drop-down plus the Layer states dialog — list with summary and note, Restore/Rename/Delete per row, the restore-property checkboxes and the off-others switch, the save form with the Replace? answer — every action typed through the engine's own prompts, so each is one undo step. `cc-ui-egui --lib` 282 green, `lang_keys` 3/3.
- 2026-12-04 SER160/SER161: 0.12.1 S1b, layer states travel with the drawing: `apps/cadcraft/io-cad/src/layerstates_file.rs` (block `CADCRAFT_LAYERSTATES`, the JSON of `doc.meta.layerStates` cut into `CCLAYERSTATES:<n>:<piece>` xdata strings of 200 bytes, joined on read, a payload that is not a non-empty array refused) wired into `dxf_write`, `dxf_read`, `dwg_save` and `dwg_import`; the DWG reader takes the raw block xdata because its entity conversion drops it. One round-trip test over DXF R12, DXF 2000 and every DWG version, plus no block for a drawing without states; `cc-io-cad` 14 + 8 + 6 + 5 green, clippy clean.
- 2026-12-04 SER159: 0.12.1 S1, layer states, engine half: `LAYERSTATE` (LAS) and `-LAYERSTATE` with the reference's prompts (`?`, Save, Restore, REname, Delete, DEscribe) and its property words, over a faithful `cc_cad::layerstates` (the 200/50 000 caps, the existing-spelling and note rules, the current layer kept on and thawed, a lost layer listed not made again, `offOthers`), with a restore as one undo step; 8 model tests and 2 end-to-end command tests, engine suite 40 + integration all green. Still open in the slice: DXF/DWG classes-block persistence and the dialog (docs/gaps.md).
- 2026-12-04 SER158: forward-port to CadCraft 0.12.1, step 1 done: `serenity-port` is rebased onto upstream `main` (`45f3fc6` -> `11b1727`, 166 commits, no conflicts; the net tree delta of those nine upstream commits is empty, so the rebased tree is byte-identical and the suites are unchanged). Step 2 has a measured plan in `docs/forward-port-0.12.1.md`: the reference is 0.12.1 of getcadcraft/cadcraft (394 command names, 511 app modules against 240 and 254 at 0.8.1; the Rust engine has 189), ten slices from layer states and layer filters through selection, dimension edits, DXF 2004-2018, plotting round 2, parametric blocks and the 0.12.1 UI patch, each landing with ported tests before code.
- 2026-11-19 SER157: the port's own test suites run **inside SerenityOS**: `tools/port/run-tests.sh` builds them with `cargo +serenity-std test --no-run`, boots an image with them and reads the logs back, and the guest reports `cc-serenity-gui` 73/73 and `cadcraft-serenity` 115/115 - the same 188 tests as the host, in 0.5 s and 3.0 s (`tools/port/os-tests.png`). Four fixes were needed: the app's host-path fixtures are embedded (`fixtures.rs`), the two pixel tests force the bitmap text face (the target records runs for the window's painter), libtest needs `--nocapture` because the target is `panic = abort`, and four file-picker paths now check `gui_ready()` instead of opening a LibGUI dialog that VERIFYs in `Gfx::FontDatabase::default_font()` without a window. The suites are built with `CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false`: Serenity's libc caps thread names at 64 bytes and std only truncates them on Linux.
- 2026-11-17 SER153: the quality gate runs again on a clean machine. `serenity-sys` was the one workspace member with no `[package.metadata.layer]`, so `cargo xtask layers` failed outright; it is layer -1 now (the C ABI that `cc-platform`, L0, stands on). `cargo xtask wasm` had been red since the vendored getrandom landed (wasm32-unknown-unknown needs getrandom's `wasm_js` backend: a `--cfg getrandom_backend` *and* the feature, both now set). The tree was 64 files away from rustfmt-clean under the pinned 1.99.0 (imports and wrapping only). Two compile errors in `--all-targets` builds: `cc-m3d-tools`'s regression tests used `core::time::Instant` (there is no such type) and `serenity-sys`'s FFI `open` clashes with the host runtime's when the crate is built as a test harness. The gate also raises the stack rustc gets (`RUST_MIN_STACK`=512 MB from xtask): the two biggest crates overflow rustc's 8 MB stack in its recursive HIR resolve and LLVM's SROA pass, which shows up as intermittent SIGSEGVs, an ICE, and rustc's own "increase rustc's stack size" hint, a different crate on each run. With that, fmt, clippy (workspace, -D warnings), assets, layers, wasm and `cargo deny check` are green, and the workspace tests pass: 140 test binaries, 1,273 tests, 0 failures (at `-j2` and without incremental compilation; at higher parallelism this machine's rustc still dies, which is a toolchain/machine limit, not a test result).
- 2026-11-05 M4.63, M6.39, M6.40, M14.9, M16.18, M3.11, M17.20: the last 0.5 exceptions: several drawings open with tabs and Tile (doctabsdiff 2913/2913), ModelCraft pictures beyond 34 a scene (up to 256), the film's VP8 inter frames (5 s 2.90 → 0.65 MB), DetailCraft's clipboard between windows (dcclipdiff 73/73), local-time dates in four zones, 0.5's words for saves / imports, panel fields filling their column
- 2026-11-05 S.16–S.17: DetailCraft's state holds members, connections and footings as compact records (text the JS's; 24,000 files and 64,000 edits as the old model): warm open + build frames13 1.75 → 1.13 ms, grid24x12x5 40.6 → 24.4 ms, 1.1–1.4× V8 at its best of 100; edits 1.1–2.9× faster; dcuidiff 1,312 / 1,312, dcdiff 44,589 / 44,589, live 9 / 9, mcpdiff 304 / 304.
- 2026-11-05 M6.36, S.15: Fix on a 200 × 164 terrain grid no longer runs out of memory (78 GB asked → 0.76 GB, 13.6 s; 0.5 takes 151 s); DetailCraft's model read typed (20,000 files read as the JSON reader does) and small builds on one thread: warm open + build frames13 5.2 → 1.75 ms (JS 1.4–4.6 by run count), sample 1.0 → 0.15 ms; dcuidiff 1,312 / 1,312, dcdiff 44,589 / 44,589.
- 2026-11-05 S.9–S.14: the spots under the frozen 0.5 JS fixed: CadCraft's full display build 0.3–0.5× → 1.2–1.75× (threaded walk and merge), the DWG view's Properties 0.8× → 1.3–1.7×, ModelCraft small files 0.5–0.6× → 1.0–2.6× (pictures decoded aside, meshes in parallel), the 3D tab's PRESSPULL 0.6× → 2.0× (definitions read from snapshot parts without JSON), point cloud colours 0.9× → 5.3× and slices 0.7× → 3.3×, BimCraft's residential tools timed (1.1–12.7×); every harness at 0 differences in en and es-MX.
- 2026-11-04 M14.5–M14.8, M16.12: DetailCraft edits on grid24x12x5 at 1.3–2× the JS (drag 0.9× → 1.6×, duplicate everything 72 s → 0.37 s; dcdiff 44,589 calls, 0 differences), bolts picked in 3D select their connection, the shop drawing dialog, `?detail` in the web build with a Chromium load test (and a stale-3D-scene fix), the Live window in 0.5 Studio's words.
- 2026-11-04 M14.4, M16.9–M16.11: DetailCraft's drag, view cube, exact cuts, Drawings dialog with issue log, kept settings (1,124 comparisons, 0 differences); Studio Live's network side (session server, SPAKE2 + sealed frames, LAN WebSocket; 0.5's JS suites pass against it) and DetailCraft co-editing with the 0.5 page; view_screenshot and DetailCraft's live tools.
- 2026-11-04 M7.20–M7.24: BimCraft's Build menu (roof plane, foundation, countertop, stair, railing, framing, terrain, pad, paving, section line, electrical), Sheets, Takeoff, IFC equipment schedule, Library credits; bmrestooldiff 304/304 steps, 74/74 IFC byte-identical, sheet and takeoff PDFs byte-identical, en and es-MX.
- 2026-11-04 M7.18–M7.19: BimCraft Library panel (LibraryCraft and feeds on the web, This file, Files…), Swap item… / update, copy / cut / paste / paste in place / duplicate / delete of placements and any element, several picked; bmclipdiff, bmlibdiff, bmuidiff, bimdiff, bmgripdiff at 0 differences in en and es-MX; 1.9–7.2× the JS.
- 2026-10-21 M7.17: BimCraft library item adapters (libitem.js: CSV, glTF / GLB, OBJ, STL, DWG / DXF blocks, IFC types, Revit families) at parity: bmlibitemdiff 880/880 files, 12,255 items; 1.2–4.4× the JS.
- 2026-10-21 M7.16: BimCraft residential sync (res-follow.js: foundations, countertops, stairs, electrical, framing and, once the ground is loaded, the terrain follow the walls in the same undo step) at parity: bmresdiff 296/296 steps, 61/61 IFC byte-identical; grips in the app 97/97, 12/12; 2.2–3.4× the JS.
- 2026-11-03 M17.14: ModelCraft's 3D view on 0.7's sheet colour in both spaces; full harness sweep 0 differences; web build loads 6 of 6.
- 2026-11-03 M17.13: CadCraft's layer rows (current, on / freeze / lock / plot, New layer, Tools) and the status bar's Object snaps; kdiff 5250/5250 en + es-MX, propsdiff 720/720.
- 2026-11-03 M17.12: dialogs as 0.7's (left title row with ✕, dimmed page behind modal ones, filled primary buttons); full harness sweep 0 differences.
- 2026-11-03 M17.11: every panel's and dialog's buttons as 0.7's outlined action buttons, 0.7's dialog headings; full harness sweep 0 differences.
- 2026-11-03 M17.10: every panel's one-line fields and tab rows in 0.7's shapes (`shell::field`, `shell::tab`); full harness sweep 0 differences.
- 2026-11-03 M17.9: PartCraft's sketch tools and BimCraft's plan tools as 0.7 toolbar groups; pcuidiff identical, bmuidiff 2568/2568.
- 2026-11-03 M17.8: TakeoffCraft's Export, Takeoff and Edit tools as 0.7's toolbar over the sheet; tkopsdiff and mkuidiff 0 different.
- 2026-11-03 M17.3–M17.7: DetailCraft, PartCraft, BimCraft (IFC view) and CivilCraft with 0.7's toolbars and docked grips; the start screen's grid as one tile; every harness at 0 differences.
- 2026-11-03 M17.2: ModelCraft's tools and MarkupCraft's tools as 0.7's toolbar groups, their docks under grips, the viewer's app-bar toggles; mcuidiff 1243/1243, mkuidiff and tkopsdiff 0 different.
- 2026-11-03 M17.1: the 0.7 look — 0.7's tokens (five presets), Archivo, the app shell (app bar, status bar, toolbar groups, dock grips, tabs, command area), CadCraft's whole window, the start screen as the website's /apps page; every harness unchanged at 0 differences (kdiff 5250/5250 en + es-MX, mk / cv / dc / pc / tk / mc / bm all identical).
- 2026-11-03 M4.57–M4.60: CadCraft's last 0.5 gaps — split panes (SPLIT / VPORTS / LINKVIEWS, saved in the VPORT table; panediff 2,010 cases 0 differences in en and es-MX), Settings › CadCraft's corner indicator (axis icon by default, the Model tab's view cube, the 3D tab's axes), My tools with CUIx import (mytoolsdiff 12,023 cases 0 differences; a 1,900-button CUIx 74 ms vs the JS's 720 ms), SHEETSET on the web (directory picker or read-only fallback); kdiff 5250/5250 en and es-MX, idiff 78 kit files 0, plotdiff 32/32. The point cloud overscan was left out: not provably equal to a full redraw.
- 2026-11-03 M11.26–M11.31: CivilCraft complete for 0.5 — the Coordinates window in full (Ground / Local, .prj, grid shift files, converting coordinates), askCrs, Use for the surface and layers moved with the system, terrain (grids, LiDAR, GeoTIFF out), DWG / DXF linework and block points, GeoTIFF pictures, map layers draped in 3D, assistant tools, long press; cvtooldiff-civil3 156/156 projects, 4,812/4,812 status lines, 46/46 files in UTC and America/Denver (es-MX 40/40), cvuidiff identical.
- 2026-10-28 M3.9–M3.10: the viewer gets BimCraft 0.5's DWG view extras (equipment schedule + CSV, model space in 3D with picking for Properties and the section plane, dynamic blocks, similar-name pictures, the desktop project folder) and the help's reader context; dwgviewdiff 0 differences in en and es-MX (29 drawings, 2,300 random DXF, 97 window status lines, 33 CSV files, 60,000 folder lookups); 3D compile 1.8–2.8× the JS.
- 2026-10-28 M4.52–M4.56: CadCraft drafting — linetypes dash on screen as on 0.5's canvas (20,000 pieces per run; ar1all's 2.35 M segments, one edit 21 ms + 25 ms GPU data vs the JS walk's 54 ms), the 3D view cube's face-on steps, Settings › CadCraft and the Properties head (PICKADD, Auto-hide, field choice), input styles with Customize / Export / Import / keys / mouse (inputdiff 24,018/24,018), LWDISPLAY on screen; kdiff 5250/5250 en and es-MX, idiff 78 kit files 0 differences, plotdiff 28/28. A DWG's links next to it on open: 0.5 does not either.
- 2026-10-28 M11.23–M11.25: CivilCraft speed — 500,000 point rows 861 → 331 ms (JS 650), a 33 MB GeoJSON read 671 → 197 ms (JS 259), its import 353 → 144 ms (JS 256), GIS export as GeoJSON 1,152 → 474 ms (JS 742); cvdiff, cvtooldiff-civil2 and cvuidiff-civil2 0 differences in UTC and America/Denver.
- 2026-10-28 M3.6–M3.8: every app in en or es-MX (cc-lang, 0.5 catalogs unchanged; the § 7 key test), the viewer's print view / frozen-per-viewport layers / Drawing panel / Find / touch, Settings, recent files, the 0.5 Markdown help; es-MX parity kdiff 4426/4426, mkuidiff 17/17, dcuidiff 58/58, tkopsdiff 61/61, cvtooldiff 76/76, mcuidiff 1200/1200 (en unchanged at 0 differences); help search 13× the JS.
- 2026-10-28 M11.18–M11.22: CivilCraft's remaining 0.5 pieces — superelevation table and diagram, drainage and the Catchment tool, legal descriptions, Settings kept between runs, the Import points dialog, touch's draft bar, Drive / Sun, GIS layers in and out, the Coordinates window, map layers in the plan, PDF and DWG; cvtooldiff-civil2 108/108 projects, 3,008/3,008 status lines, 28/28 files and cvuidiff-civil2 identical in UTC and America/Denver.
- 2026-10-28 M4.50–M4.51: POINTCLOUDATTACH / POINTCLOUD (pointcloud.js over io-civil raw LAS / LAZ records; the cloud under the drawing, its snap, sheet viewports, the 3D tab on the GPU) and SWBOUT: kdiff 224/224 + 176/176, full seed 1 5250/5250, 13 clouds identical (10.6 M points), saves 7 × 78/78, SWBOUT 208/208 files; open 2.2–3.2×, redraw 2.7–8×, snap grid 2.3–10× the JS.
- 2026-10-27 M15.3: web speed: a browser CPU profile showed 74 % of a cold Carey read in dlmalloc's memory growth and V8's GC; wasmalloc on the web: Carey first read 1,835 → 417 ms (JS 975), open → first frame 2,686 → 717 ms (JS 1,730); display list trig as V8 (web = desktop = 0.5 JS exactly on 149 DWGs + 156 DXFs); wasm-opt pinned (Ubuntu's binaryen 108 broke the build: the live test site does not start).
- 2026-10-21 M11.17: GeoTIFF tiles under one pixel refused (civil_raster fuzz timeout: a 7.7e-304 TileLength walked ~1e305 tile rows); regression test + seed.
- 2026-10-21 M4.40: CadCraft's LISP (new crate cc-lisp; APPLOAD, (command …), DCL dialogs, vla-, ALIASEDIT / REINIT / DELBLOCKS; MCP script_run lisp): lispdiff 6 × 2366/2366, kdiff-cadlisp 571/571, mcpdiff 304/304; 1.8–4.8× the JS.
- 2026-10-21 M4.24: CadCraft 3D commands (EXTRUDE with Taper / Path, SWEEP, REVOLVE, BOX, WEDGE, CYLINDER, EXPORT3D / STLOUT / OBJOUT / GLBOUT) on ModelCraft's kernel, one undo step each, and the 3D model in DWG / DXF: kdiff 182/182, saves byte-identical 4 × 78/78, read-back 52/52; 1.8–37× the JS.
- 2026-10-21 M4.25–M4.26: CadCraft's 3D tab (ws3d-core.js on ModelCraft's tools; PRESSPULL 3DORBIT VIEW VSCURRENT, booleans, MOVE / COPY / ROTATE / ERASE on solids, units that scale the solids) and its view in the window: kdiff 3D scenarios 453/453, full 4426/4426, random 3D input 5600/5600; 1.1–66× the JS per step.
- 2026-10-21 M4.23: constraints and parameters (new crate cc-gcons: gsolve.js, gcons.js, params-doc.js, ckeep.js; pcommands.js commands; the Parameters panel and constraint bars; DWG / DXF CCREF + CADCRAFT_PARAMETRIC) at kdiff parity (244/244) and byte-identical saves (idiff --constraints 4 × 78/78); 2.1–12× the JS.
- 2026-10-21 M4.22: LIBRARY (the Library panel: item files, credits) and INSERT File / Library (blockcopy.js, libplace.js) at kdiff parity (162/162, 31/31); INSERT File 1.5–4.2× the JS.
- 2026-10-21 M4.21: PUBLISH (several sheets in one PDF) and pictures in plotted PDFs (pictures.js pdfImage, the Plot dialog's dpi cap) at kdiff parity (80/80); plot number text, zlib-rs and parallel sheets: PUBLISH 3.0–5.7× the JS (was 0.6–0.8×); plotdiff 1128/1128.
- 2026-10-21 M6.26: ModelCraft scenes' Play (every 3.2 s, Stop / Esc); mcuidiff --edit --lights --play 7,040/7,040 status lines, 6,691/6,691 files identical to 0.5.
- 2026-10-21 M6.25: ModelCraft Render a picture… — Fast (GPU accumulation: jittered camera, sun disc and sky light shadow-mapped, lamps, ACES) and High quality (compute path tracer over a box tree); cleanSettings 3,000/3,000 as 0.5.
- 2026-10-21 M6.24: ModelCraft Lights panel and lamp editor (the Light tool, lamp marks picked in the view); mcuidiff --edit --lights 7,040/7,040 status lines, 6,704/6,704 files identical to 0.5; an undo dropping the open group no longer selects it.
- 2026-10-21 M6.23: ModelCraft material textures drawn by code (textures.js ported, texdiff 180/180 byte-identical, 1.1× the JS) in the 3D view and the Materials swatches.
- 2026-10-21 S.4–S.8: block lists shared copy-on-write, undo / redo that move objects, clipboards without copies: Carey XATTACH 0.6× → 1.8× the JS, SELECT ALL + MOVE 1.1× → 1.6×, EXPLODE ALL 0.9× → 1.5×, ERASE ALL + UNDO 0.8× → 1.7×; ModelCraft undo 0.3–0.5× → 3.5–4.8×; TakeoffCraft copy + paste in place 0.4× → 0.7×; DXF 2000 save 1.0× (unchanged); kdiff / idiff / tkopsdiff / mdiff / tdiff / mcuidiff as before.
- 2026-10-21 M6.22: ModelCraft sun shadows in the 3D view (shadow map + shadow-catching ground, as view3d.js); +6 ms a frame on the 50k-face model.
- 2026-10-21 M6.21: ModelCraft components that stretch (Stretch this copy… dialog, part rules per axis with a repeated part's spacing); mcuidiff --edit full sweep 7,040/7,040 status lines and 6,651/6,651 saved files identical to 0.5; stretching 6–8× faster than 0.5.
- 2026-10-21 M16.8: dates 0.5 writes in local time are local in the port too (zip dates, KISS, LandXML, MarkupCraft lists) through cc-clock (jiff); mkuidiff / mkdiff / todiff / cvuidiff / cvdiff / dcuidiff / tkopsdiff 0 differences under UTC, Denver, Kolkata, Auckland and at DST changes.
- 2026-10-21 M11.16: GeoTIFF reads capped at 1 GB of cells (was 3.2 GB): civil_raster fuzz OOM fixed, regression test + seed.
- 2026-10-21 S.1–S.3: number text without the 1100-digit expansion (cc-takeoff num_str, cc-cad to_fixed) and a typed GLB writer: TakeoffCraft marked PDF 0.3× → 4.5× the JS, CivilCraft section sheets PDF 0.4× → 1.4×, TakeoffCraft 3D + GLB 0.9× → 2.0×; tkopsdiff 61/61, 262/262; cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files (section sheets PDF included).
- 2026-10-20 M6.20: ModelCraft solids (union, subtract by two clicks, intersect), intersect faces, IFC storeys dialog, drawing axes (place, align to face, reset); saved files identical to 0.5 (mcuidiff --edit).
- 2026-10-20 M6.19: ModelCraft copy / cut / paste (the copy follows the pointer) / paste in place, duplicate and move, flip and flipped copy, 3D text (text3d.js on a ported Clipper2 polytree: CrossSection Simplify / Decompose, csdiff 2,000/2,000 bit-identical); saved files identical to 0.5 (mcuidiff --edit).
- 2026-10-20 M6.18: the m3d_tools fuzz timeout in add_edge fixed: past 1,024 edges with a NaN end (left by splitting a zero-length edge, doubled by every edge drawn, as in the frozen JS) addEdge stops splitting them; below the cap the results stay the JS's (mdiff seeds 1–10, tdiff, mfdiff identical).
- 2026-10-20 M9.19: MarkupCraft BCF export / import, compare picture overlay, nudge / align line-up and whole-set compare; mkuidiff full sweep 17/17 scenarios and 194/194 status lines identical to 0.5.
- 2026-10-20 M9.18: MarkupCraft cut-outs, spaces, legends, sheet links (PDF links on save) and the punch list; title blocks read at open as 0.5 does; mkuidiff 15/15 scenarios identical; editing actions 1.2–17× faster than 0.5.
- 2026-10-20 M9.17: MarkupCraft picture and signature stamps, the signature pad, reply photos and the tool chest (presets, import / export); pictures read under `image::Limits` (fuzzed); mkuidiff chest + pictures identical to 0.5, 28/28 status lines.
- 2026-10-20 M9.16: MarkupCraft copy / paste, the Markups list (filters, order, jump, CSV / XLSX / PDF summary), replies, sheet rename and the Pages menu; mkuidiff 10/10 scenarios with 104/104 status lines identical to 0.5.
- 2026-10-20 M4.20: BVSTATE BVHIDE BVSHOW (visibility states of a dynamic block in BEDIT; references follow) at kdiff parity (78/78); final sweep kdiff 5073/5073, idiff --xrefs 624/624 byte-identical.
- 2026-10-20 M4.19: IMAGEATTACH IMAGE IMAGECLIP at kdiff parity (58/58); pictures (PNG / JPEG, image crate with limits, fuzz target cad_raster) drawn in the window and the viewer; placed pictures save byte-identically.
- 2026-10-20 M4.18: XATTACH XREF (? Attach Reload Bind Detach, Bind clipped part) XCLIP at kdiff parity (135/135 scenario records); the linked and clipped drawings save byte-identically (idiff --xrefs); walk clips XCLIP'd references (screen, plots, extents); files come through Host::pick_drawing / the window's picker.
- 2026-10-20 M4.17: UCS PLAN TURNLEFT TURNRIGHT TURNWORLD, LWDISPLAY POLARANG, COUNT at kdiff parity (2002/2002 scenario records; random seeds 3/4/7 2800/2800 each); the window turns its view to the UCS and has polar tracking (F10); every new command faster than 0.5.
- 2026-10-19 M4.16: LAYOUT MVIEW VPORTS MSPACE PSPACE VPLAYER VIEWLABEL NAMEDVIEW at kdiff parity; sheets made by them save byte-identically in DWG 2000–2018, DXF 2000 and DXF R12 (idiff --sheets 624/624); LAYOUT 2.1–3.6× faster than 0.5.
- 2026-10-19 M4.15: clipboard (COPYCLIP CUTCLIP COPYBASE PASTECLIP PASTEORIG), QSELECT SELECTSIMILAR FIND with the Quick select and Find dialogs, UNITS; kdiff scenarios 1928/1928; every new command 1.6–9.7× faster than 0.5 on Carey and the floor plan.
- 2026-10-19 M4.14: objects' extra data (xdata, unknown codes) shared copy-on-write in cc-cad; SELECT ALL + MOVE on the 9k floor plan 219 → 15 ms (JS 42), ARRAY 211 → 26, MATCHPROP 110 → 22, ERASE + UNDO 29 → 8; every drafttime row now faster than 0.5; kdiff / propsdiff / plotdiff / mcpdiff / idiff --save unchanged.
- 2026-10-18 M4.12: Plot to PDF (plot.js) in the window, the CLI and MCP `drawing_plot`; 1128/1128 kit plots + 32/32 byte-identical to 0.5 (plain streams).
- 2026-10-18 M4.11: Properties panel (propdefs.js / propexpr.js), each edit one undo step; 720/720 records identical to 0.5.
- 2026-10-18 M4.10: HATCH (pick inside), DIM family, FILLET / CHAMFER, STRETCH, ARRAY, BLOCK / INSERT / BEDIT, MATCHPROP and 40 more commands; 8,600 + 1,386 command-line records identical to 0.5.
- 2026-10-18 M13.4: PartCraft rebuilds over 60 ms on a thread (newest part wins); configurations follow parameter edits, Configurations panel; 257 steps / 27 files byte-identical
- 2026-10-18 M13.3: PartCraft sketcher (every 0.5 sketch tool, relations, dimensions, live drag) and feature tools (extrude … shell, edge / face picking, edit, delete, move, rename); pcuidiff scenarios: 239 steps and 22 files byte-identical to 0.5
- 2026-10-18 M14.3: DetailCraft modelling tools in the app (placing with snapping, connections, clipboard, transforms, windows / lasso, grids, levels, phases, holes, copes, Settings, plan / elevation); 558/558 status lines and files identical to the frozen 0.5 doing the same; 1.5–2.9× the JS on a 2820-member model.
- 2026-10-18 M6.17: ModelCraft's panels (Entity info, Outliner, Components, Colors, Materials, Tags, Style + sun, Scenes, 3D-print check) and inference keys in the app; 4,076 / 4,076 saved files and 4,000 / 4,000 status lines byte-identical to 0.5 after the same actions.

- 2026-10-20 M7.15: BimCraft library items placed from the plan (ifc-place.js in cc-bim; turn, wall snap, typed X, Y, the item-number dialog, one undo step each); bmlibdiff 188/188 engine steps and 16/16 IFC on IFC2X3 / IFC4 / IFC4X3, app 73/73 status lines and 8/8 IFC + plan PDFs identical to 0.5; letting go 3.1× the JS.
- 2026-10-20 M7.14: BimCraft plan grips (wall ends and middles with the wall tool's snapping, doors and windows slid along or onto walls, one undo step per drag); bmgripdiff 248/248 status lines, 28/28 saved IFC and plan PDFs identical to 0.5; drag preview 2.9–3.7×, letting go 2.2–3.3× the JS.
- 2026-10-19 M11.14: CivilCraft lasso (Shift+drag that bends; window / crossing / fence, Space cycles) and the point settings (row order, renumbering, start); cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files identical to 0.5; lasso 5.2× the JS on a 500k survey.
- 2026-10-19 M11.13: CivilCraft Properties edits: names, corridor and superelevation, pad elevation and slopes, structures, pipes and inverts, feature-line elevations / grades / raise / offset, parcel courses, points, project and network rules (civil.prop); identical to 0.5 in cvtooldiff.
- 2026-10-19 M11.12: CivilCraft feature lines in the profile (WL.20) and the curve / vertical-curve "why" fixes with the design minimum radius (WL.23); identical to 0.5 in cvtooldiff.
- 2026-10-19 M11.11: CivilCraft cross-section sheets (PDF) and mass haul from the alignment's Sample lines (dialogs, diagram, CSV); cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files (PDFs inflated) identical to 0.5.
- 2026-10-18 M11.10: CivilCraft survey points: Shift+click / box / Ctrl+A selection, copy, cut, paste, duplicate, Delete; 52/52 projects byte-identical to 0.5.
- 2026-10-18 M11.9: CivilCraft section panel and sample lines; 48/48 projects and 4/4 section CSVs byte-identical to 0.5.
- 2026-10-18 M11.8: CivilCraft profile panel (ground, design, curves, PVI drag / add / delete, PI and PVI tables typed); 44/44 projects byte-identical to 0.5.
- 2026-10-18 M11.7: CivilCraft drawing tools (alignment, pad, pipes, breakline, boundary, feature line, parcel), traverse and deed-calls dialogs, grips and Delete in the app; 40/40 projects byte-identical to 0.5 after the same clicks; 1.8–2.8× the JS on a 500k-point survey.
- 2026-10-18 M9.15 Several PDFs per plan set (MarkupCraft + TakeoffCraft) and Compare sheets by changed lines with Cloud the changes; saved files identical to the 0.5 JS.
- 2026-10-18 M9.14 MarkupCraft: every 0.5 drawing tool, select / move / grips, text editor and Properties panel in the app; saved PDFs identical to the 0.5 JS (16/16); open 40-270×, save 10-24× the JS.
- 2026-10-18 M9.13 TakeoffCraft panels in the app (item settings, assemblies, bid areas + alternates, deducts, slopes, cut-outs): 12/12 exports identical to the 0.5 JS after 166 edits.
- 2026-10-18 M13/M14/M15: PartCraft view (rebuild kernel, history, parameters, exports at byte parity), DetailCraft view (properties, reports, clash, every export at parity), PartCraft's mesh kernel on cc-manifold (M12) at exact parity; wasm threads built and measured slower (allocator lock), not shipped.
- 2026-10-17 M8–M11: TakeoffCraft, MarkupCraft, BimCraft, CivilCraft, DetailCraft and PartCraft engines at exact parity; PDF sheet view with markup and takeoff tools, exports and Auto count; CivilCraft view and exports at parity.
- 2026-10-16 M6/M7 apps started: ModelCraft's tools (exact parity, 6,000 records) and formats (801/801) in Rust and in the app (edit, open SKP/OBJ/GLB/DAE, export 8 formats); BimCraft's IFC 3D view with picking, properties, storeys, section cut.
- 2026-10-16 M5 + engines: DXF 2000 save 1.26× JS, per-object edit display cache, golden references in CI, nightly fuzz OOM fixed; cc-m3d (ModelCraft's kernel) at exact parity; cc-skp 27/27, cc-ifc 118/118 + 115/115, cc-manifold identical to the wasm on 11,093 cases; 3D viewport (cc-render mesh3d, ui view3d) on desktop and web.

- 2026-10-16 M4: drafting (Doc, geometry, command line, commands, undo), DWG writer, CadCraft's DWG/DXF import and DWG/DXF save at byte parity; Edit + Save as in the app; deployed.
- 2026-10-16 M3: viewer (model + sheets with viewports, pan/zoom, layers, texts, xrefs) on desktop and web (WebGPU only), deployed.
- 2026-10-16 M2: cc-dwg reader in Rust at full-model parity (78/78), 2.6–4.2× faster than 0.5 JS; fuzz target; CLI `info`, `convert --json`, `parity`, `bench`.
- 2026-10-15 M1: workspace, lints, xtask gate.
- 2026-12-22 REPO.15: the merged 0.14 suite (pull request 2) passes fmt and clippy again. `cc-m3d`, `cc-io-m3d`, `cc-markup`, `cc-takeoff`, `cc-part`, `cc-detail` and four more crates allow `indexing_slicing`, `unwrap_used`, the arithmetic and cast lints and the style lints the merged code trips, in their own Cargo.toml, tests included (the per-crate denies in lib.rs came out). Compile fixes: `cadcraft-cli` (WriteOpts `shell`, SheetRef `size` and `size_mm`) and two `ui-egui` tests. Burn-down: rewrite the merged modules with `get()`, iterators and checked arithmetic, then delete the allows.
- 2026-12-22 REPO.16: pull request 3 (the second 0.14 suite pass) is in, and the gate passes its fmt, clippy and test steps except the open defect below. Fixed on the way: `earcut` has its work budget again (PR 2's rewrite had dropped it, and `earcut_lost_ring_timeout` ran for hours); the 24 more language keys and the 10 common help topics the suite's code and help pages use; `lang_keys` looks in each app's overlay catalogs; the route window keeps numbers as doubles; `tkarc::preview` no longer refuses the last input; `parse_degrees` kept a minus sign twice; `issue:{json}` records the issue instead of opening the form; and stale test expectations (preset count, extra-surface ground, walls all round, weight scale, link-view control characters, IFC test needing a group, report copied message, whole-inch fractions). OPEN: `cc_m3d::edges::reface` drops the merged bottom and top faces of a box made from 12 triangles when its footprint is, for example, 1 x 1.5 or 2 x 3, so Wrap's `solid_from_tris` finds the solid not closed (`mcwrap::wrap_dialog_opens_applies_and_replaces` is `#[ignore]` until it is fixed).
- 2026-12-25 REPO.18: the remote CI after pull request 3. Fixed: the gate ran out of disk linking ~500 test binaries (debug info off in CI, the runner's unused SDKs removed); two DetailCraft reinforced-concrete oracle tests compared floats exactly and failed on macOS by the last digit (now compared to 1e-9); `cad_raster` fuzz found a panic in the png crate 0.18.1 (a palette whose length is not a multiple of 3), now an error in `cc_io_cad::raster::decode` and MarkupCraft's `picture` decoding, with tests; the platforms matrix no longer cancels Windows when macOS fails. Open: the Windows result has not been seen yet; the png crate has no newer release with a fix.
- 2026-12-25 FP17.101–FP17.123 (REPO.19): the nine CadCraft core modules that had no Rust function (classes, standards, tables-cad stand-alone part, hatch-gradient, diagram, pdf-vector, ole, metafile, hosted-client) are ported as libraries with the JavaScript run under node as the oracle; no commands or dialogs; what is left out per module is in docs/gaps.md. Open: the 41 `gradient.*` language keys are in no Rust catalog; `arrays.js` and `dyn-eval.js` (partial) are not done; the table engine `tables.js` is not in the tree.
- 2026-12-25 REPO.20: the CI after REPO.18: the gate now passes fmt, clippy, test, assets, layers, wasm and deny and stopped at the fuzz smoke. The `detail_state` target compared the typed DetailCraft model (file format 4) with `reference.rs`, the format-2 reader it began as, and failed on any file of format 3 or 4: `check_read` now skips files newer than the reference reader (every fuzz target was run for 30 s locally with nightly and passes). Windows: one BimCraft FFT test compared floats exactly (now to 1e-9). Open: `reference.rs` is no longer an oracle for formats 3 and 4; a macOS and Windows result for the whole workspace is still to be seen.
