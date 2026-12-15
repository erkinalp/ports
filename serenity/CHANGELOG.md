# Changelog

This repository is the Rust port of CadCraft: the same applications, the same file formats, the same words, for the
desktop, the browser and SerenityOS. Entries below follow the milestones in `ROADMAP.md`; the reference for every
behaviour is the CadCraft JavaScript application this port derives from.

## Attribution

The features under "0.12.1 forward-port" are ported from **CadCraft 0.12.1** — `github.com/getcadcraft/cadcraft`, tag
`cadcraft-v0.12.1` (published 2026-11-30), Apache-2.0 — the JavaScript application this repository is the Rust port of.
Its modules (`app/*.js`), its own test suite (`tests/bin/test-cadcraft.mjs`) and its `lang/en.json` catalogue are the
specification each slice was written against, and several were run under `node` to pin the exact behaviour. The
`layerstate.*`, `layerfilter.*`, `xdata.*`, `page setup`/`plotstyle.*`, `blockparams.*`/`expr.*` and the other 0.12.1-only
strings in `assets/lang/cadcraft/0.12.1/en.json` come from that release's catalogue (see `ASSETS.md`).

The features under "0.14.0 forward-port" are ported in the same way from **CadCraft 0.14.0** — the same repository, tag
`cadcraft-v0.14.0` (published 2026-12-11), Apache-2.0. The strings that release added are in
`assets/lang/cadcraft/0.14.0/en.json` (see `ASSETS.md`); where that release's own tests had no case for a command, the
expected values in this repository's tests come from running the release's modules under `node` on the same input.

The features under "0.14.2 forward-port" are ported in the same way from **CadCraft 0.14.2** — the same repository, tag
`cadcraft-v0.14.2` (published 2026-12-13), Apache-2.0 — and its shared shell (`devshell/site/` at the same tag). The
strings that release added are in `assets/lang/cadcraft/0.14.2/en.json` (see `ASSETS.md`).

The rest of the port follows CadCraft 0.5 (the build this fork started from), and the applications, names and marks are
CadCraft's own. Third-party code and assets are listed in `THIRD_PARTY.md` and `ASSETS.md` respectively.

## 2026-12-15 — ModelCraft forward-port to 0.14.0: slice 116

- `FP14.modelcraft.116`: **Catmull-Clark subdivision** (0.7 MD.4): new `cc_m3d::subdiv` ports `mesh/subdiv.js` —
  `SHARP_SCALE`, `crease_of` (open edge infinite, else the `crease` layer × 4), the one-level `step` (face points
  averaged, edge points midpoint on open/sharp/flat else the smooth blend by sharpness, vertex points with the
  (F + 2R + (n−3)V)/n rule, crease/border (6V+a+b)/8, corners staying, semi-sharp creases by the average sharpness,
  each n-gon to n quads, corner/vertex/face layers interpolated, paint/hidden/face material copied, sharp flags and
  the residual crease layer carried), `subdivide(levels, flat)` and `limit_positions` (interior (n²V+4ΣE+ΣF)/(n(n+5)),
  crease (4V+a+b)/6, corners stay, non-quad neighbourhoods stay). JS-oracle test `subdiv` (node against
  app/mesh/subdiv.js at the tag): cube 1 level 26/24/96 area 2.881936078 volume 0.416666667, 2 levels 98/96/384
  area 2.431929488 volume 0.350117206, flat 26/24/96 area 6 volume 1, limit v0 0.25 and v8 0.195216049; open quad
  9/4/16 area 1; crease edge sharpness 4 gives the 0.75 layer at indices 3/12/32/39, crease1 2 levels area 2.54736332
  volume 0.369161179; uv/vertex/face layers, face material and sharp flags carried. Passing. Open: mesh/relief.js,
  pattern-skin.js, applyMod/evaluate; sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh.

## 2026-12-15 — ModelCraft forward-port to 0.14.0: slice 115

- `FP14.modelcraft.115`: **mesh ops: subdivide, loop cut, bridge, spin, bisect, knife, grid fill** (0.7 MD.2): `cc_m3d::mesh_ops`
  completes `mesh/ops.js` with `subdivide` (cut edges; quads become a Coons grid when all four edges are cut, triangles a
  four-triangle grid at one cut, other faces gain the points), `loop_cut`/`ring_from` (edge ring through quads, strips,
  `slide`, new loop edges), `bridge_loops` (two open border loops paired by rotation/direction for the shortest quads,
  `need_two_loops`/`loops_differ`/`bridge_dir`), `spin` (extrude region or open edges round an axis, caps, full-turn
  weld), `bisect` (plane cut, shared points, split at two points), `knife` (points on edges or vertices, walk across
  faces in the plane through the points and the eye) and `grid_fill` (open border loop to a quad grid via a Coons
  patch, `span`/`offset`, `need_even_loop`). JS-oracle test `mesh_ops_subdiv` (node against app/mesh/ops.js at the
  tag): subdivide cube face 5/4/8 and 2 cuts 12/9/13, quad 2 cuts 12/9, triangle 1 cut 3/4, triangle 2 cuts 6/0,
  ring 4/4, loopCut 4/4 and cuts2 8/12, slide 0.3 x 0.35/0.65, bridge 4 faces 8/6/6/12 area 6 volume -1, spin full
  4/24/21/42 area 13, half 4/20/15/30 area 8.267766953, edge spins, bisect all 4/4 and one 2/1, knife edge midpoints
  3/2 and vertices 0/1, gridFill hole default 4 faces 25/16/32 and span1 off1 3 faces 24/15/30. Passing. Open:
  mesh/subdiv.js, relief.js, pattern-skin.js, applyMod/evaluate; then sculpt, lassoPick/picker/camera, UV, mesh curves,
  divide, shading, remesh.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 111

- `FP14.modelcraft.111`: **mesh ops, first part** (0.7 MD.2): new `cc_m3d::mesh_ops` ports the ops.js helpers the modifier
  stack needs now — `new_vert` (vertex layers copied), `vertex_normals` (area-weighted face normals summed per vertex,
  optional face subset, unit), `delete_elems` (faces/edges/vertices, removeFaces, dead loose vertices), `merge_verts`
  (centre/first/last/point with remap), `merge_by_distance` (grid hashing, 27-cell neighbourhood, remap) and
  `smooth_verts` (Laplacian, border vertices using the two border neighbours, repeat), plus `remap` (replaceFaces with the
  surviving corners, drop repeated corners/small faces) and Mesh accessors half_edge_vertex/next/prev/next_v/vertex_half_edge/
  face_mat_index. JS-oracle test (node against app/mesh/ops.js at the tag): tetra vertex normals (-0.57735… for v0, unit
  axes for v1–v3), newVert id 4/nv 5, smooth v0 → (0.166667,0.166667,0.166667), mergeByDistance of an extra (1e-4,0,0)
  vertex → 1 merged, 4 verts/4 faces. Passing. Open from ops.js: extrude/inset/dissolve/fill/subdivide/loopCut/ringFrom/
  bridgeLoops/bevel/flipFaces/spin/bisect/knife/gridFill/slideRails/shrinkFatten/creases/falloffWeights; then subdiv.js,
  relief.js, pattern-skin.js and applyMod/evaluate; sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading,
  remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 110

- `FP14.modelcraft.110`: **modifier stack configuration and combine** (0.7 MD.3): `mesh_modifiers` gains MOD_TYPES,
  `clean_params` for all 17 modifier types (scale/mirror/array/subsurf/bevel/solidify/boolean/displace/weld/decimate/
  smooth/lattice/curve/deform/shrinkwrap/relief/pattern with the JS num/int/bool/one/vec3/facs/ref clamps, deform lo/hi
  swap, relief image regex), `clean_mods` (<=32, bad type dropped, on/view/render, control-stripped name <=60),
  `new_mod`, `refs_of` (boolean/shrinkwrap object, lattice, relief picture, curve/array-mode-curve) and `combine`
  (copies of meshes with optional point maps and flip — mirrored faces reverse corners and shift edge flags — paints
  merged by table, flags and the layers every part shares carried). JS-oracle test (node against app/mesh/modifiers.js
  at the tag): cleanMods on a 6-entry sample (scale off/name "a b"/factors, array count 1000 mode curve ref, boolean
  union d2, deform stretch factor -0.95 lo 0.2 hi 0.8, nope dropped, smooth factor 2), refsOf two refs, MOD_TYPES, and
  combine square + mapped flipped triangle (7 verts, 2 faces, area 1.5, 3 tris, uv [0,0.5] and [0,0.2], fm [-1,-1]).
  Passing. Open: applyMod/evaluate (need mesh/ops.js, subdiv.js, relief.js, pattern-skin.js), sculpt, lassoPick/
  picker/camera, UV, mesh curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 109

- `FP14.modelcraft.109`: **modifiers decimateTris** (0.7 MD.3): `mesh_modifiers::decimate_tris(pos, tri, target,
  DecimateOpts{lock, manifold})` ports app/mesh/modifiers.js — per-vertex quadrics from face normals, open-border square
  planes (×10, ×4), a lazy min-heap of edges by the cost of the merged quadric at the midpoint (a locked end stays), stale
  entries re-pushed at today's cost, the optional link condition and the flip guard, collapse with parent union, dead
  degenerate triangles, neighbour re-push, and the compact output {pos, tri, keep, vsrc}. JS-ORACLE TEST (node against
  the module): pos/tri of 5 points/5 triangles, target 3 → keep [0,3,4], vsrc [0,1,2,4], tri [0,1,2,1,2,0,1,2,3] and
  positions; target 2 → keep [4], vsrc [1,2,4], tri [0,1,2] and positions; locked first vertex target 2 → keep [0,3],
  vsrc [0,1,2], tri [0,1,2,1,2,0], positions. All 3 mesh_modifiers tests pass. Open: applyMod/evaluate, sculpt,
  lassoPick/picker/camera, UV, mesh curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 108

- `FP14.modelcraft.108`: **modifiers nearestOnTris** (0.7 MD.3): `mesh_modifiers::NearestOnTris::new(pos, tri)` builds the
  triangle boxes and BoxTree (size = diagonal or 1) and `nearest(p)` searches with a radius growing from size/64 in up
  to 30 steps (accepting a hit only when d ≤ r), using Ericson's closest-on-triangle point; returns NearHit {q, d, t}.
  JS-oracle test (node against app/mesh/modifiers.js at the tag): for the two triangles of the modular test, p
  (0.2,0.2,0.1) → q (0.2,0.2,0) d 0.1 t 0; p (2,2,2) → q (0.5,0.5,0) d 2.915476 t 0; p (0,0,0.5) → d 0 t 1. Passing.
  Open: decimateTris and applyMod/evaluate, then sculpt, lassoPick/picker/camera, UV, mesh curves, divide, shading,
  remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 107

- `FP14.modelcraft.107`: **bvh** (0.11 PERF foundation): new `cc_m3d::bvh` ports app/bvh.js — `BoxTree::new` with the
  median split on the longest centre axis (LEAF 6, select), `walk`, `box_query`, `ray` (slab test with the side
  handling and fixed tmax) and `boxes_of` (6 numbers per item with pad); min/max of the whole tree. JS-oracle test (node
  against app/bvh.js at the tag): boxesOf pad 0.1 for three unit cubes (values [-0.1,-0.1,-0.1,1.1,1.1,1.1] etc),
  min/max, box query [0,1,2], ray query [0,1,2], walk [] for lo.x>1.5, a point query hitting only cube 2. Passing.
  Open: dynamic tmax in ray (the {t} object form), then the mesh modules (lassoPick/picker/camera, sculpt, UV,
  modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh curves, divide, shading, remesh); print-split and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 106

- `FP14.modelcraft.106`: **mesh primitives** (0.7 MD.2): new `cc_m3d::mesh_primitives` ports app/mesh/primitives.js —
  `make_primitive(name, PrimOpts)` for PRIMITIVES plane, grid, cube, circle (ring or fan), cylinder, cone, uvsphere,
  icosphere (midpoint subdivision) and torus, with the JS clamps, the uv corner layer, sharp edges where faces bend
  past 30° (cube) and the cylinder/cone rims (cap vs side), and the new Mesh accessors half_edge_twin/half_edge_face/
  half_edge_flag/or_half_edge_flag. JS-oracle test (node against app/mesh/primitives.js at the tag) checks each
  primitive's verts/faces/edges/tris, area, volume, bounds, first uv and sharp-edge count (e.g. cube area 24 volume 8
  sharp 24; cylinder area 17.1962 volume 5.1962 sharp 24; uvsphere 26/32/56; icosphere 42/80/120; torus area 7.9373).
  Passing. Open: lassoPick/picker/camera, sculpt, UV, modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh
  curves, divide, shading, remesh; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 105

- `FP14.modelcraft.105`: **mesh sets** (0.14): new `cc_m3d::mesh_sets` ports app/mesh/sets.js — `clean_name` (lowercase,
  spaces to -, allowed a–z0–9/-_.:, leading non-alnum dropped, 48 max), set layers `set.<v|e|f>.<name>` on the Mesh
  attribute API, `list_sets` (sorted, live member counts), `members`, `create_set`/`assign_set`/`add_to_set`/
  `take_from_set`/`delete_set`/`rename_set`/`drop_empty` with the JS codes (set_name, set_exists, set_missing, bad).
  JS-oracle test (node against app/mesh/sets.js at the tag): cleanName ["my-set","a-bc","123abc",""], sets list with
  attr/count, members, add/take/assign, rename/dropEmpty names, delete, duplicate set_exists. Passing. Open: lassoPick/
  picker/camera, sculpt, UV, modifiers applyMod/evaluate + decimateTris/nearestOnTris, mesh curves, divide, shading,
  remesh, primitives; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 104

- `FP14.modelcraft.104`: **Mesh helpers** (0.7 MD.1): `slot_copy` (toState cut to slots in use, dead included),
  `slot_hash` (FNV-1a over counts/corners/faces/flags with base36, "17mirr3.8.24.6"), `path_steps` (the journal steps
  from a state to the current one: base columns plus named attribute columns, paint ops, None for open edits/lost
  states/layer ops) and `apply_steps` (replay those steps on a fresh mesh, no journal). JS-ORACLE TEST: slotCopy shape
  and hash, two edits (move v1, remove face 0 + paint a) give two dir=1 steps (first c [0,0,0], i [3,4,5], val [2,3,4];
  second 18 writes and paint op at 17 "a"), pathSteps(current) [], apply on a fresh cube gives pos [2,3,4], 5 faces,
  paint a and hash "1eabsic.8.24.6". All 3 mesh_ws tests pass. Open: the mesh modules on top (lassoPick/picker/camera,
  sculpt, UV, sets, modifiers applyMod/evaluate/decimateTris/nearestOnTris, mesh curves, divide, shading, remesh,
  primitives); print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 103

- `FP14.modelcraft.103`: **Mesh file side and earcut** (0.7 MD.1): in `mesh_ws`, `bulk` (_bulk: fill an empty mesh from
  arrays, dropping repeated-vertex faces, pairing twins, splitting extra fans with vertFrom), `from_lists`, `to_arrays`
  (compact, renumbered; fm/ff/vf/hf and attrs in file order), `from_arrays`, `to_json` (format 1, base64 little-endian
  f64/i32/f32/u8, optional fm/paints/ff/vf/hf, attrs) / `from_json` (validated counts, bounds, corners, paints via
  isPaint, flags kept on both halves, attrs checked and mapped), `append_mesh` (vertices, paints, missing layers, faces via
  replaceFaces, flags and layer values copied), `clone_mesh`, `to_state`/`from_state` (slot-exact columns, no history),
  and a new `earcut` module porting app/earcut.js (holes, ear clipping, local-intersection cure, split polygon) wired
  into triangulate for n-gons and unsplittable quads. JS-ORACLE TESTS: JSON keys/roundtrip (8 verts, 6 faces, uv [0.25,
  0.5], paint a, hidden face), arrays (fc 4s, fi first face 0,3,2,1, fm/ff, 48 uv numbers), append to empty (6 faces, area
  6, volume 1, 12 tris), state (8/24/6) and fromState info; earcut concave pentagon area 3 and square-with-hole area 12
  (8 triangles). All pass. Open: pathSteps/applySteps/slotCopy/slotHash, the mesh modules on top (lassoPick/picker/camera,
  sculpt, UV, sets, modifiers applyMod/evaluate/decimateTris/nearestOnTris, mesh curves, divide, shading, remesh,
  primitives); print-split and live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 102

- `FP14.modelcraft.102`: **Mesh workspace core** (0.7 MD.1): new `cc_m3d::mesh_ws` ports app/mesh.js — the column-based
  half-edge storage (P/vHe/vFl, hV/hNx/hPv/hTw/hF/hFl, fHe/fFl/fMat), reserve growth, journaled writes, dead/flag and
  count queries, faceCorners/faceVerts/outgoing/findHe/isBoundaryVert/fixV, addVertex/addFace (validation: bad,
  nonmanifold; twin pairing, sharp/seam and edge attributes carried), removeFaces + splitFans (fans split with copied
  vertex layers), replaceFaces (remove then add, opening pairs, edge/face/corner/edge layers and flags, vertex fan
  splitting), setEdgeFlag/setFaceFlag/setVertFlag/setFaceMat, paints, the attribute API (add/remove/has/info/names/array/
  get/set, uv/setUv), Newell normals/area/center/planar, triangulate (triangles and quads directly, larger faces fan —
  earcut open), cornerNormals (custom normal layer, flat, sharp-split fans), bounds, info, and the delta undo journal
  (begin/end/cancel/goto/hasState/stateCount/journalBytes/gc with paint and attribute ops). JS-ORACLE TEST (node against
  app/mesh.js at the tag): cube counts 8/12/24/6, findHe(0,1)=8, twin sharp, uv [0.25,0.5], normal (0,0,-1), center
  (0.5,0.5,0), info area 6 volume 1 tris 12; removeFaces([0]) gives 8 verts/5 faces/4 boundary/open; undo state 1
  (8,5,4) -> state 0 (8,6,0) -> state 1 (8,5,4), moved pos (2,3,4); replaceFaces splitting a quad into four triangles
  creates faces 6..9, no split vertices, 9 verts/9 faces/closed. Open: toJSON/fromJSON/_bulk, appendMesh, clone,
  toArrays/toState, earcut n-gons; then lassoPick/picker/camera, sculpt, UV, sets, modifiers applyMod/evaluate,
  decimateTris/nearestOnTris, mesh curves, divide, shading, remesh, primitives.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 101

- `FP14.modelcraft.101`: **mesh modifier geometry helpers** (0.7 MD.3): `cc_m3d::mesh_modifiers` ports the parts of
  app/mesh/modifiers.js that do not need the mesh workspace — `noise3` (the int32/imul hash lattice value noise, with JS
  ToInt32), `lattice_displace` (the cage's bilinear face, linear edge and corner blend over the displacement map) and
  `curve_frames` (polyline frames by arc length with the up-vector choice). JS-oracle test (node against the module):
  noise −0.233469494569 / −0.353120029644, lattice (0.025, 0.1, 0.225), curve length 2 and frames at 0.5/1.5. Open: the
  Mesh workspace class (lassoPick, sculpt, UV, sets, applyMod/evaluate, nearestOnTris and mesh edit ops depend on it),
  the rest of the mesh modules; print-split and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 100

- `FP14.modelcraft.100`: **mesh lasso loop** (0.14): `cc_m3d::mesh_lasso` ports thin, makeLoop and inLoop from
  app/mesh/lasso-select.js (the loop with points closer than step px dropped, the bounds and the scanline even-odd
  point test); the JS-oracle test (node against the module) pins the thinned loop, bounds and inside [true,false,true]
  for (5,5), (15,5), (0,0). Open: lassoPick (needs mesh/picker/camera), the remaining mesh modules (sculpt, mesh
  curves, divide, modifiers, UV, shading, sets, remesh); print-split splitForPrint/connectors/numbers/sheet/zip and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 99

- `FP14.modelcraft.99`: **loop cut** (0.12 DC.118): `cc_m3d::loopcut` ports loopcut.js — `ring_of` (faces by edge,
  quad-and-convex test, across to the opposite edge, forward/back walks closing on the picked edge or ending at a cap,
  ring edges/steps/faces), `fractions_for` (one t or equal parts, LOOP_MAX), the checks (mesh object, no ring, bad
  ratios, too close to the corners), `loop_plan` (the cross lines without changing the def), `loop_cut` (splits each
  ring edge at the ratios, chains the corners, rewrites each ring face as strips with the original winding and creates
  the other strips through fresh_face, adds the cross edges in ring order, returns verts/edges/faces) and `ratio_at_ray`.
  Test builds a cube Def, checks the closed 4-face ring, the 4-line plan at 0.5, the cut (4 new corners at edge
  midpoints, 4 new faces, 4 cross edges), the invalid ratio and the ray ratio. Open: the remaining mesh modules (sculpt,
  mesh curves, divide, modifiers, UV, shading, sets/remesh); print-split splitForPrint/connectors/numbers/sheet/zip and
  the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 98

- `FP14.modelcraft.98`: **mesh-reduce** (0.14 MW.149, first of the mesh modules): `cc_m3d::mesh_reduce` ports
  app/mesh-reduce.js — read/weld on a 1e-9 box grid and normalise to a unit box, per-vertex quadrics (area-weighted
  face planes), border/UV-seam/paint planes (BORDER_WEIGHT), the binary heap of edge candidates by quadric error
  (ties by vertex numbers), the candidate order end/end/mid/least-error, joinable (2 shared faces, border guards,
  no doubled faces), keepsFaces (no flip > 90°, no flattening, no degenerate), collapse with UV transfer and version
  bumps, and the SAMPLES=2000 grid nearest-triangle deviation report; `reduce(input, share | triangles, keepBorders)`
  returns positions/indices/paints/uvs/stats or the codes bad/too-small. JS-oracle test on the Cube: triangles 8 →
  after 8, deviation 0.40090381368774364 (1e-9), pos 18/idx 24; triangles 4 and 3 → after 4, deviation
  0.655369644267239, pos 12/idx 12; share 0.5 → 6; bad share / target ≥ before refused. Open: the remaining mesh
  modules (sculpt, loop cut, mesh curves, divide, modifiers, UV, shading, sets/remesh).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 97

- `FP14.modelcraft.97`: **cc-nurbs fit: the tolerance rebuild pass** (0.8 SU.747b): `far_between` (samples both ways plus
  golden-section refinement of the three worst places), `rebuild_smooth` (straight-line shortcut with end-tangent check,
  bend-measured bentKnots alternative, handle-aware least-squares fitWith with end tangents at degree > 1, spare-knot
  thinning, early found curve, the JS control-count search 2..40 then ×1.12) and `rebuild_to_tolerance` (corners split
  and join, error bounds, None when no fewer points fit); `curve_from_polyline` now uses the JS tolerance thinning
  (rebuildToTolerance at 0.9·tol) in place of the earlier direct interpolation. The new test fit_tolerance_oracle pins
  the JS module's outputs (16-point sine cubic at tol 0.01 → 14 points, maxDeviation 0.007406493764375389; the
  q polyline → degree 2, 5 control points, maxDeviation 0, knot ~0.5041). All 4 nurbs_fit tests pass. Open: the mesh
  modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 96

- `FP14.modelcraft.96`: **cc-nurbs fit: corners, straightness and curveFromPolyline** (0.8 SU.747b): `corners` (split at
  interior knots of multiplicity ≥ degree and compare end tangents), `straightness` (furthest offset along the chord if
  the run never turns back), and `curve_from_polyline` (dedup points, detect a closed run and rotate it to a corner, split
  at turns > corner, straight runs as lines, degree-3 interpolation per smooth run with a smooth seam for a closed run,
  join the pieces); test covers an L polyline (two joined lines, corner kept), a collinear run (one line) and a closed
  square (starts and ends together). The JS's rebuild-to-tolerance pass (rebuildSmooth/rebuildToTolerance) inside
  curveFromPolyline and rebuild_to_tolerance itself remain open, as documented. All 3 nurbs_fit tests pass.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 95

- `FP14.modelcraft.95`: **cc-nurbs construct extend** (0.8 SU.747b): `extend(s, edge, length)` — validate the edge, swap to u
  and flip for the u0 edge, reparam to [0,1], split at the last interior knot to get the last span, extend its polynomial
  with de Casteljau past u=1 (both directions of the extension piece), add the new knot row and reparam, find the
  parameter du by secant steps on the mid iso-curve's arc length, then restore the flip/direction; returns (surface,
  length reached, joint). Test extends the unit square past u1, u0 and v1 by 1 (2×1 / 1×2 rectangles, area 2, far end
  points), and refuses length 0 and a bad edge. All 7 nurbs_construct tests pass. Open: fit rebuildToTolerance/
  curveFromPolyline, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 94

- `FP14.modelcraft.94`: **cc-nurbs construct network** (0.8 SU.747b): `network(profiles, guides, tol, fitTol)` — order
  guides along the first profile and profiles along the first guide by curveCurve, check the gap (nurbs.err.network_gap),
  turn curves running backwards, measure own parameters at the crossings, average/normalise them, trim the curves, refit
  each family onto shared parameters with pchip (fitTo), blend with lofts along u and v plus the tensor-interpolated
  crossing points (make_same + sum_nets), measure the deviation; test builds the unit square from two profiles and two
  guides (midpoint, area 1, small gap/deviation), refuses too few curves and a gap. All 6 nurbs_construct tests pass.
  Open: construct extend, fit rebuildToTolerance/curveFromPolyline, the mesh modules; print-split splitForPrint/
  connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 93

- `FP14.modelcraft.93`: cc-nurbs **closestPoint pole handling** (0.8 SU.747b): in `nurbs_surface::closest_point`, sampling
  detects an iso-curve that is a single point at a domain boundary (three points within 1e-12 of the surface size) and
  skips that sample unless it is the target point itself (the JS pole rule); test checks a revolved cone: the axis point
  at z=0.5 gives the expected closest point (radius 0.25, z 0.25, d=sqrt(0.125)) and an on-surface point gives 0. All 4
  nurbs_surface tests pass. Open: construct network/extend, fit rebuildToTolerance/curveFromPolyline, the mesh modules;
  print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 92

- `FP14.modelcraft.92`: **cc-nurbs curveCurve** (0.8 SU.747b): `nurbs_curve::curve_curve` (closest pair of parameters:
  97 samples along A, each with closest_param on B, then up to 40 Newton steps on |A(s) − B(t)|² with partial
  derivatives, clamped; keeps the better) returning CurvePair {s, t, d}; test checks parallel lines 1 apart, crossing
  lines (distance 0 at s=0.5) and a separated segment (endpoint gap 1). All 7 nurbs_curve tests pass. Open: construct
  network/extend, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 91

- `FP14.modelcraft.91`: **cc-nurbs construct offset and rebuild** (0.8 SU.747b): `offset(s, d, tol, maxCvs)` (reparametrise
  to [0,1], evaluate point + normal·d, fitSurfaceTo at degree max(3, deg), starting from the surface's control counts) and
  `rebuild_surface(s, nu, nv, du, dv)` (resample nu*4/nv*4 at least 16 each way, fitSurfaceGrid on clamped uniform
  knots, midpoint deviation); test offsets the flat unit square by 1 along +Z (midpoint z=1, area 1, deviation < 1e-7),
  offsets by 0 and rebuilds the square with 2×2 degree-1 controls exactly. All 5 nurbs_construct tests pass. Open:
  construct network/extend/curveCurve, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh
  modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 90

- `FP14.modelcraft.90`: **cc-nurbs construct polynomial and Coons** (0.8 SU.747b): `polynomial` (a rational curve fitted
  as polynomial within tol by fitTo of its [0,1] reparameterisation, 0 deviation for a polynomial) and `coons` (orient
  the four boundary curves a/b/l/r to meet, corner-gap check nurbs.err.corners, convert each to polynomial, blend with
  ruled(a,b) + swap(ruled(l,r)) − planarPatch for the bilinear term, with make_same net elevation/knot union and
  sum_nets); test checks the unit-square Coons patch (midpoint, area 1), an off-corner boundary refused and polynomial of
  a line. All 4 nurbs_construct tests pass. Open: construct network/offset/extend/curveCurve/rebuild, fit
  rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split splitForPrint/
  connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 89

- `FP14.modelcraft.89`: **cc-nurbs construct frames and sweeps** (0.8 SU.747b): `nurbs_construct` gains `frames`
  (rotation-minimising double reflection or 'fixed', start normal from `up`, curvature vector or perp), `place_profile`
  (profile coordinates in the start frame turned/scaled into a frame), `sweep_by` (sections doubled until the mid-section
  deviation ≤ tol, lofted degree 3), `sweep1` (rmf/fixed, optional scale/twist closures, up, maxSections) and `sweep2`
  (rails 1/2 frame with X along the rail gap and Z from both tangents, profile-on-rails check, keepHeight); test sweeps a
  vertical unit profile along the X rail and between two parallel rails (unit squares, deviation < 1e-9) and refuses an
  off-rail profile. All 3 nurbs_construct tests pass. Open: construct network/coons/offset/extend/curveCurve/polynomial/
  rebuild, fit rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the mesh modules; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 88

- `FP14.modelcraft.88`: **cc-nurbs loft** (0.8 SU.747b): `nurbs_construct::loft` with skinParams (v parameters averaged over
  the control-point columns by chord or centripetal), compatible sections, one interpolate_many over the columns (shared
  homogeneous values so rational sections stay exact), sections/sections_order errors; test lofts two parallel unit lines
  into the unit square (area 1, midpoint) and a three-section loft with degree 2 passing the middle section at t=0.5,
  plus the errors. Both nurbs_construct tests pass. Open: construct frames/sweep1/sweep2/network/coons/offset/extend/
  curveCurve/polynomial/rebuild and the MW.408 function end tangents, fit rebuildToTolerance/curveFromPolyline,
  closestPoint pole handling, the meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the live print
  stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 87

- `FP14.modelcraft.87`: **cc-nurbs fit: many lists and surface fits** (0.8 SU.747b): `interpolate_many` (one interpolation
  matrix for many homogeneous lists, optional end derivatives, InterpMany rows), `lsq_many` (shared least-squares with
  ends fixed, the two-control case returning the ends), `fit_surface_grid` (rows along v then columns along u, tensor
  least squares), `fit_surface_to` (refine control counts until the sampled deviation within tol), and `fit_to` (fit a
  parametric function on [0,1]); test checks two homogeneous lists' quadratic interpolation control (1,2) passing (1,1)
  at t=0.5, an exact bilinear surface fit, fitSurfaceTo on u·v with deviation < 1e-9, and fitTo on a quadratic. Both
  nurbs_fit tests pass. Open: rebuildToTolerance, curveFromPolyline, closestPoint pole handling, construct
  loft/frames/sweep1/sweep2/network/coons/offset/extend/curveCurve/polynomial/rebuild, the meshes; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 86

- `FP14.modelcraft.86`: **cc-nurbs construct core** (0.8 SU.747b): `cc_m3d::nurbs_construct` with compatible (degree raise to
  max, [0,1] reparam, union knots, insert missing multiplicities, snap to one vector), extrude, ruled, revolve (A8.1:
  profile in u, rotation in v, rational quadratic arcs, axis/on-axis errors) and planarPatch; test checks the extruded
  unit square (area 1), ruled interpolation, compatible lifting a quadratic and a line to one knot vector with the
  endpoints kept, a quarter cylinder from a vertical profile (endpoints, 45° midpoint, area π/2) and the axis errors,
  and planarPatch (area 2). Open: loft, frames, sweep1/sweep2, network, coons, offset, extend, curveCurve, polynomial,
  rebuild, interpolateMany/fitSurface*/fitTo/rebuildToTolerance/curveFromPolyline, closestPoint pole handling, the
  meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 85

- `FP14.modelcraft.85`: **cc-nurbs fit core** (0.8 SU.747b): `cc_m3d::nurbs_fit` with `params` (chord/centripetal/uniform),
  `averaged_knots` (eq. 9.8/A9.1), `interpolate` (A9.1 with optional end derivatives, each adding one control point and
  one parameter copy), `fit_fixed_knots` (least squares with ends fixed, § 9.4.1), `approximate`, `deviation` and
  `rebuild`; test checks chords, averaged knots [0,0,0,0.25,0.75,1,1,1], interpolation through a quadratic's three
  points, end tangents honoured with d0/d1, the exact least-squares line through 5 collinear points, rebuild deviation
  and the count error. Open: interpolateMany, fitSurfaceGrid/fitSurfaceTo, fitTo, rebuildToTolerance, curveFromPolyline,
  construct.js, closestPoint pole handling, the meshes; print-split splitForPrint/connectors/numbers/sheet/zip and the
  live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 84

- `FP14.modelcraft.84`: **cc-nurbs analysis** (0.8 SU.747b): `nurbs_analysis` gains `maps` (tessellation with K, H, kmax from
  |H ± sqrt(H²−K)| and ranges), `comb` (curvature comb teeth q = p − scale·κN and max curvature), `iso_lines` (exact
  iso-curves evenly spaced in u and v) and `deviation` (closest-point distances: max, mean, rms, at, per-point d); test
  checks the flat patch's zero K/H/kmax, the quadratic Bézier's comb (max curvature 1 at u=0.5, tooth pointing away from
  the centre), 3×2 iso-lines and the deviation of two points (max 2, mean 1, rms sqrt 2). All 2 nurbs_vec tests pass.
  Open: construct/fit, closestPoint pole handling, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/
  zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 83

- `FP14.modelcraft.83`: **cc-nurbs surface closestPoint and tessellation** (0.8 SU.747b): `closest_point` (sample every
  span at deg+2 in each direction, seam-wrap detection by comparing the direction's ends, up to 40 damped Newton steps
  with clamping and half-step fallback) and `tessellate` (parameter lines per span from the second-derivative bound
  n ≥ h·sqrt(M/(4·tol)), clamp 2..maxPerSpan, analytic normals/uVs, triangle indices, optional K/H); test checks closest
  point on a flat patch (u 0.3, v 0.4, height 5), clamping outside, and the 2×2 tessellation with indices, normals, uvs
  and zero K/H. All 3 nurbs_surface tests pass. Open: closestPoint's pole handling, construct/fit,
  maps/comb/isoLines/deviation, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip and the live
  print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 82

- `FP14.modelcraft.82`: **cc-nurbs surface operations and edges** (0.8 SU.747b): `nurbs_surface` gains rowsOf/fromRows helpers,
  insert_knot/refine/elevate/reverse (row-wise through the curve operations), swap, split, reparam, transform, bbox, size,
  area (5 × 5 Gauss–Legendre over 2 × 2 pieces per knot-span cell), and edge_params/edge_uv/edge_curve for u0/u1/v0/v1;
  test checks knot insertion/refinement/elevation shape, reverse, swap, split, reparam, transform, bbox/size, area 1 for
  the unit square, edge params/UV/curve and the edge error. Both nurbs_surface tests pass. Open: closestPoint/tessellate,
  construct/fit, maps/comb/isoLines/deviation, the mesh modules; print-split splitForPrint/connectors/numbers/sheet/zip
  and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 81

- `FP14.modelcraft.81`: **cc-nurbs surface core** (0.8 SU.747b): `cc_m3d::nurbs_surface` ports cleanSurface (nurbs.err.*
  codes), domainU/domainV, hgrid, fromHGrid, point (A4.3), derivs (A3.6/A4.4 with the homogeneous quotient), normal (Su×Sv
  with the collapsed-edge limits and interior fallback), forms (E,F,G,L,M,N), curvature (K,H,k1,k2 and principal
  directions), normalCurvature and isoCurve; test checks a flat bilinear patch (point, derivatives, normal, forms,
  curvature 0, normal curvature 0, iso-curves along u/v, hgrid roundtrip, degree/cv-count codes). Open: surface
  insertKnot/refine/elevate/split/area/closestPoint/tessellate, edges/construct/fit, maps/comb/isoLines/deviation and the
  meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 80

- `FP14.modelcraft.80`: **cc-nurbs join** (0.8 SU.747b): `join(curves, tol)` joins curves end to start (turning each next
  one round when its far end is the near one, or reversing the first when that makes the meet), raises each piece to
  the highest degree, reparameterises by arc length, scales homogeneous weights so the shared weight matches and
  averages the shared control point, with `nurbs.err.cv_count`/`join_gap`; test joins two lines end to end (length 2,
  endpoints), joins a reversed piece to the first, and refuses a gap / empty list. All 6 nurbs_curve tests pass. Open:
  surface.js, construct/fit, maps/comb/isoLines/deviation, the meshes; print-split splitForPrint/connectors/numbers/
  sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 79

- `FP14.modelcraft.79`: **cc-nurbs removeKnot and the knot-removal pass** (0.8 SU.747b): `remove_knot` (A5.8: homogeneous
  tolerance § 5.4, copies removed while the curve stays within tol, `Removed { curve, removed }`) and the post-pass in
  `elevate` and `reduce` that removes `p − m` copies of each original interior knot (elevate tol 1e-10 × curve size,
  reduce the remaining tol); test checks removing an inserted knot from a line keeps the line, no-knot removal returns
  0, and a split quadratic raised to degree 3 has one copy removed (multiplicity 2, C1) with matching points. All 5
  nurbs_curve tests pass. Open: join, surface.js, construct/fit, maps/comb/isoLines/deviation, the meshes; print-split
  splitForPrint/connectors/numbers/sheet/zip and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 78

- `FP14.modelcraft.78`: **cc-nurbs decompose, elevate and reduce** (0.8 SU.747b): `decompose` (Bézier pieces of each span),
  `elevate` (eq. 5.36 degree raise per piece, assembled) and `reduce` (eq. 5.41/5.42 piece reduction with the
  re-elevation error bound, None over tol); test checks one-piece decomposition, an elevated quadratic's points, the
  reduced cubic recovering the quadratic (error < 1e-12), a real quadratic refusing to reduce, and MAX_DEG. Open:
  removeKnot (A5.8) and the knot-removal pass after elevate/reduce, join, surface.js, maps/comb/isoLines/deviation and
  the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 77

- `FP14.modelcraft.77`: **cc-nurbs closestParam and curve constructors** (0.8 SU.747b): `closest_param` (samples every
  span then up to 30 Newton steps, keeping the better), `polyline`, `arc` (A7.1 rational quadratic with 1–4 pieces),
  `circle` and `same_curve`; test checks the closest point on a line, starting guess improved, polyline knots/points,
  quarter arc endpoints/midpoint/length, circle radius/rational knots, and sameCurve on a line and its reverse. Open:
  removeKnot/elevate/reduce, join, surface.js, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 76

- `FP14.modelcraft.76`: **cc-nurbs curve operations** (0.8 SU.747b): `insert_knot` (A5.1), `refine`, `split`, `segment`,
  `reverse`, `reparam`, `transform`, `ends_of`, `bbox`, `arc_length` (Gauss–Legendre 8 points on 4 pieces per span),
  `param_at_length` (bracketed Newton) and `tessellate` (quarter-point chord check); test checks knot insertion on a
  line, split/segment/reverse/reparam/transform/ends/bbox, length 2, half-length parameter, and tessellation. Open:
  removeKnot/elevate/reduce, closestParam, arc/circle/join, surface.js, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 75

- `FP14.modelcraft.75`: **cc-nurbs curve data and evaluation** (0.8 SU.747b): `cc_m3d::nurbs_curve` with `Curve`,
  `clean_curve` (the nurbs.err.* codes), `domain`, `is_rational`, `hcvs`, `from_h`, `point` (A4.1), `derivs`
  (A3.2/A4.2), `tangent`, `curvature`, `curvature_vector`, `torsion` and `line`; test checks a line, a quadratic Bézier
  at its apex (point, tangent, curvature 1, curvature vector down, torsion 0), the homogeneous roundtrip and the
  cleanCurve codes. Open: surface.js, knot insertion/elevation/reduction, closestParam/arcLength/bbox/tessellate,
  arc/circle/join, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 74

- `FP14.modelcraft.74`: **cc-nurbs vec and zebra** (0.8 SU.747b): `cc_m3d::nurbs_vec` ports vec.js (add, sub, mul, dot,
  len, dist, cross, norm, lerp, comb, angle via atan2 of |a×b| and a·b, perp, xform, Gaussian solve with partial
  pivoting); `cc_m3d::nurbs_analysis` begins analysis.js with `zebra_value`, `zebra` and `ranges`; test checks the
  vector helpers, tiny angle accuracy, perp, xform point/direction, solve and singular, a zebra phase in [0,1), the
  band choice and finite ranges. Open: curve/surface evaluation, maps/comb/isoLines/deviation and the meshes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 73

- `FP14.modelcraft.73`: **cc-nurbs basis (Priority 2 start)** (0.8 SU.747b): `cc_m3d::nurbs_basis` ports nurbs/basis.js —
  `find_span` (A2.1), `basis_funs` (A2.2), `ders_basis_funs` (A2.3), `multiplicity`, `distinct_knots`,
  `clamped_uniform`, `knot_problem` codes, `greville`, `binomial` and `KTOL`; test checks the clamped uniform knots,
  span ends, partition of unity, derivatives summing to 1/0, multiplicity/distinct knots, Greville values, the knot
  problem codes and binomial. Open: the rest of cc-nurbs and the mesh modules.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 72

- `FP14.modelcraft.72`: **split for printing: the bed grid** (0.8 SU.929): `cc_io_m3d::print_split` with `grid_for_bed`
  (fewest pieces, the six orientations, extra on cut axes, slack, no-turning preference) and `grid_planes` (the cut
  planes of a grid); the split08 grid assertions are ported (300 cube → 2×2×2 of 150, 300 bed whole, 500 rod → 3,
  240 plank turned perm 2,0,1, bad bed None, three planes at 150). Open: `splitForPrint` (manifold cuts, connectors,
  numbers), the assembly sheet and zip, and the live print stage UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 71

- `FP14.modelcraft.71`: **model add-on data and the grid bin's stage/plates** (0.14 MW.474): `Model::addons` (JSON carried by
  the model file as `"addons"`, written only when not null; load reads it) and a roundtrip test; the grid bin per-plate
  layout reads `print3d › plates › bed` when the model has one within 10–5000 mm (stageBed) else the dialog's bed, counts
  the plates already in use, and on Make stores `{count (never lowered), current, bed}` in `print3d › plates` like
  plate-pieces-mc.js keep; the preview and plan apply the same plated offsets. Open: the live print stage and
  print-split.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 70

- `FP14.modelcraft.70`: **sweeping a multi-part group as the union of its solids** (0.14 MW.122): `wrap::placement_parts_tris`
  lists one triangle list per face definition in the placement; the swept dialog takes the flat list for a single part,
  refuses over 60000 triangles, and otherwise unions the parts through `ManifoldBool::join` before sweeping; test covers
  the two-part group listing (24 triangles). Open: print-split/stage and grid bin stage pieces.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 69

- `FP14.modelcraft.69`: the swept dialog's **two-point picks** (0.14 MW.122): the `sweptpts` tool (33 in the tool list)
  takes two snapped clicks with the dialog's first/second hints and hands back to Select keeping
  `Tools::swept_pick_pts/_done`; the dialog's From two points button sets the slide X/Y/Z from the two points and Pick two
  points sets the turn axis to the line through them (axis "pts" with a second point pair); tool test added. Open:
  sweeping a multi-part group as the union of its solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 68

- `FP14.modelcraft.68`: the **Swept solid dialog** (0.14 MW.122): `mcswept.rs` and `model.edit=swept-solid`,
  `swept-cancel`, `swept-make`; one selected closed solid, Move Slide (X/Y/Z) or Turn (axis Z/X/Y, through X/Y/Z, angle,
  largest gap), the live volume/steps/gap line and a turnable preview of the result, and Make keeping the triangles
  through `wrap::keep_solid` (else a mesh) in one undo step, selecting the new placement. Open: two-point slide/axis
  picking and sweeping a multi-part group as the union of its solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 67

- `FP14.modelcraft.67`: swept solid's **keepSolid** (0.14 MW.122): `cc_m3d::wrap::keep_solid` builds the group of faces
  with `solid_from_tris` first, reads the result back as closed with the triangles' volume (0.1 %), falls back to the
  triangles kept as a mesh group, softens at 30°; None when neither is closed. Test: a cube's swept triangles are kept
  as a closed group with the cube's volume and an open shell is refused. Open: the swept-solid dialog/UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 66

- `FP14.modelcraft.66`: the sweep **output shell tidy** (0.14 MW.122): `clean_tris` welds the result triangles by corner
  position, runs `tidy`, `solid_shells` and `widen`, and both `slide_solid` and `turn_solid` use it before their closed
  and volume checks (the turn still does its `apart` nudging first). The slide, turn and helper tests pass.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 65

- `FP14.modelcraft.65`: the swept solid's **shell tidy helpers** (0.14 MW.122): `swept::solid_shells` (drops shells thinner
  than a micrometre), `swept::widen` (steps the middle corner of a flat triangle aside) and `swept::tidy` (collapses
  edges under 4 µm and flips flat triangles only where the surface stays closed), ported from swept-solid.js; a helper
  test checks the thin duplicate shell drop, the flat triangle opened and a clean box kept. Not yet wired into the
  slide/turn output (the turn uses its own `apart` nudging). Open: `keepSolid` and the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 64

- `FP14.modelcraft.64`: **swept solid: the turn** (0.14 MW.122): `swept::turn_steps` (the sagitta rule, 45° cap and
  360-step cap) and `swept::turn_solid` (axis frame, forward face parts, `cut_narrow` halving, hulls per piece, one step
  solid/end/hulls, binary-exponent union of turned copies, `apart` corner nudging, closed and volume checks; Turn has
  steps, gap, outside and widest); the JS turn assertions are ported (90° and finer gap with the 10-step sagitta rule,
  -90°, X/Y, full 360° ring, step-rule assertions, zero-turn/axis/not-solid guards). Open: `keepSolid`, `solidShells`/
  `tidy`/`widen`, and the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 63

- `FP14.modelcraft.63`: **swept solid: the straight slide** (0.14 MW.122): `cc_io_m3d::swept` (`slide_solid`,
  `is_closed`, `signed_volume`, ready guards and the hulls/union through the manifold kernel, corners on the binary
  grid, output snapped to 1 µm, closed and volume checks); the JS slide assertions are ported (30, diagonal, negative,
  slanted, short, L with the notch kept, zero-slide/not-solid/too-fine, inside-out copy) with 1 mm³ volume tolerances
  for the Rust kernel's output precision. Open: `turnSolid`, `keepSolid`, `turnSteps`, the shell tidy/apart/widen and
  the swept-solid UI.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 62

- `FP14.modelcraft.62`: **grid bin used plates and placement units** (0.14 MW.474): `gb_used_plates` counts the plates
  already holding something from the open context's placement boxes (model metres → bed mm, plate step and centre test
  like ps-plates.js usedPlates) and the per-plate layout starts after them; the grid bin, picture frame and vase dialogs
  now divide their mm geometry by 1000 when placing (the JS placeParts) instead of creating raw-mm parts. Open: the
  print stage's live bed and storing the plate count with the model.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 61

- `FP14.modelcraft.61`: the grid bin dialog's **preview and plan show the per-plate offsets** (0.14 MW.474): when One piece
  per plate is on with Split, the built parts are cloned and shifted by the same layout before the preview and plan are
  drawn. Open: the print stage's live bed, counting plates already in use, storing the plate count with the model.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 60

- `FP14.modelcraft.60`: the grid bin's **One piece per plate** option (0.14 MW.474): a `per_plate` checkbox under Split
  (serde default so older saved settings still load); on Make the split pieces are laid out one in the middle of a
  bed-sized plate each (plates in a row to the right, plateStep = bedW + max(30, 20 %)), an oversize piece beside the
  plates, using the dialog's Bed width/depth; preview/plan keep their own offsets. Open: the print stage's live bed and
  the count of plates already in use (the layout starts at plate 0).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 59

- `FP14.modelcraft.59`: **drag for letters and kept shapes** from the Shapes shelf (0.14 MW.445): letters are now 36 px
  clickable/draggable tiles, and each kept shape has a ⠿ drag handle; dragging starts `shapes-drag:letter:<ch>` (typed
  letter sizes when chosen) or `shapes-drag:mine:<id>` (the kept clip), which sets the Shapes tool state and uses the
  same drop path through the Shapes tool at the pointer, restoring the previous tool.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 58

- `FP14.modelcraft.58`: **drag from the Shapes shelf** (0.14 MW.445): dragging a recipe or starter tile starts a placement
  (the tile sets the Shapes tool state, switches to the Shapes tool, remembers the previous tool); releasing over the
  view runs the Shapes tool at the drop point (snap and place through its `down`), then returns to the previous tool;
  dragging outside cancels. Open: dragging letters and kept shapes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 57

- `FP14.modelcraft.57`: **dialog settings and My shapes persistence** (0.14): `McSet` gains `extras` (carried in settings.json
  as `modelcraft.extras`, the counterpart of the JS localStorage keys, merged from the open ModelView's `ui_prefs`);
  the grid bin, picture frame, vase and Shapes panel state (serde derive) and the My shapes store are saved there each
  frame and restored when a dialog or the shelf opens; `cc-ui-egui` depends on serde (Cargo.lock updated). Open: the
  grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 56

- `FP14.modelcraft.56`: the vase profile canvas gains **add a point on the line** (0.13 MW.101): a click on the polyline
  (within 12 px of the interpolated radius, up to 12 points) inserts a point between its two sorted neighbours; the
  points text field follows. Open: the turnable vase preview and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 55

- `FP14.modelcraft.55`: the vase dialog's **drawn-profile canvas editor** (0.13 MW.101): the fraction/radius profile is
  drawn in a 220×200 box with axes and a polyline; dragging a point changes its radius (endpoints keep f = 0/1),
  double-clicking a point removes it while more than 3 remain; the points text field follows every change. Open: adding
  a point on the line, the turnable preview and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 54

- `FP14.modelcraft.54`: the dialogs' **pointer-turn previews** (grid bin, picture frame, vase): `mcpreview::draw` now
  takes the dialogs' ids, tracks yaw/pitch in memory, turns on drag, projects orthographically and draws the triangles
  depth-sorted with flat shading (no backface cull). Open: localStorage settings and the grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 53

- `FP14.modelcraft.53`: the grid bin **baseplate plan canvas** (0.13 MW.102): the built baseplate pieces are drawn in
  plan (their xy boxes, scaled to the extents, numbered like the JS plan) beside the preview picture. Open: the
  pointer-turn preview, localStorage settings, the per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 52

- `FP14.modelcraft.52`: **dialog preview pictures** (0.13/0.14): `mcpreview` draws the built triangles' icon faces (same
  flat-shaded look as the Shapes shelf) in a 300 × 150 box inside the grid bin, picture frame and vase dialogs. Open: the
  pointer-turn and plan canvases, localStorage settings, the grid bin per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 51

- `FP14.modelcraft.51`: **My shapes rename and tool placement** (0.14 MW.445): `shapes-mine-rename:<id>` renames a kept
  shape from the panel's name field (with a ✎ button beside ×); `Tools` carries `shapes_mine`/`shapes_mine_name` and the
  Shapes tool pastes the kept clip at the click with its box centred in one undo step; the tool test covers the kept
  shape as well as box, starter and letter. Open: browser localStorage persistence and drag from the panel.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 50

- `FP14.modelcraft.50`: **My shapes** in the Shapes shelf (0.14 MW.445): a session store (`SessionMine` implementing
  shapesextra's MineStorage); Keep selection copies the selected placements with `copy_clip` under the typed name; the
  My shapes tab lists them (pick/delete); Insert pastes the kept clip at the view middle with its box centred through
  `paste_clip` in one undo step; the JS localStorage store, rename and tool placement of kept shapes are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 49

- `FP14.modelcraft.49`: the Shapes shelf's **icon pictures** (0.14 MW.445): each recipe and starter is drawn as a 52 px
  clickable tile from `shapesplace::icon_faces` (flat-shaded faces, a selection border), the label underneath, and the
  letters are larger buttons. Open: drag from the panel and My shapes.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 48

- `FP14.modelcraft.48`: the Vase dialog's **drawn profile entry and outline picker** (0.13 MW.101): a text field of
  fraction:radius pairs used when the body is drawn (refused as profile when unreadable), and `vase-pick-outline` takes a
  selected face's outer loop (mm) as the outline and sets the cross-section to outline; errors for a missing outline.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 47

- `FP14.modelcraft.47`: the **Shapes tool places letters and starter models** (0.14 MW.445): ShapesTool reads the panel's
  chosen kind (recipe / letter / starter), places a letter through `text3d::text_def` (centred by its bounding box, the
  typed height/depth) or a starter as a group of its parts on the clicked ground/face, snapping and along the face
  normal, one undo step and selection; Tools carries shapes_kind/shapes_letter/shapes_start and the panel picks feed
  them; `cc-m3d-tools` now depends on `cc-io-m3d` (Cargo.lock updated). Tool test extended with a starter and letter.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 46

- `FP14.modelcraft.46`: the Shapes shelf's **letters and starter models** (0.14 MW.445): the panel gains the Letters and
  Starters tabs, the A–Z/0–9 list with Height/Depth sizes, the five starters, and Insert places a letter as a text3d solid
  (`text_def`, one undo step) or a starter as a group of its mesh parts; panel actions shapes-letter and shapes-start.
  Open: drag from the panel, tool placement of letters/starters, My shapes and icon pictures.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 45

- `FP14.modelcraft.45`: the **Shapes tool** (0.14 MW.445): `cc_m3d_tools::ShapesTool` in the tool list (32) — a click on
  the ground or a face snaps there, stands the chosen recipe along the face normal (toward the viewer), places it as a
  group in one undo step and selects it; the shelf panel's pick and sizes feed `Tools::shapes_id`/`shapes_sizes`; a
  palette and toolbar entry, the `sh.*`/`ui.tool.shapes` catalog strings, and a click test. Open: letters, starter
  models, My shapes, icon pictures, drag from the panel and text3d letter solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 44

- `FP14.modelcraft.44`: the **Shapes shelf panel** (0.14 MW.445): `mcshapes.rs`, `model.edit=shapes`, `shapes-pick`,
  `shapes-cancel` and `shapes-insert`; the basic/flat/building groups, search over names and ids, the recipe list, the
  sizes of the chosen recipe (typed lengths, ratios as percent, integer counts) and Insert at the view middle with
  `make_shape` and the placing matrix, as a group definition in one undo step. Open: the click-on-view/drag tool, the
  letters and starter models, My shapes, the icon pictures and text3d letter solids.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 43

- `FP14.modelcraft.43`: the wood joint dialog's **side picture** (0.13 MW.106): the host and tongue rectangles seen along
  the seat's v axis, the tenon and the pocket drawn from the current figures and joint, fitted into the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 42

- `FP14.modelcraft.42`: the remaining **vase assertions** (0.13 MW.101): the polygon-8-to-round twist-90 case (mouth ring
  of 96 at radius ~35, turned a quarter), the star case (closed, thinnest under the wall at the tips, a star mouth for
  the lip), ribs/rings/diamond patterns closed with the ribs wall check, and the star and plain lids; extended in
  `m3d/tests/vase.rs`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 41

- `FP14.modelcraft.41`: the **Wood joint dialog** (0.13 MW.106): `mcwoodjoint.rs`, `model.edit=woodjoint` (and
  `wood-joint`), `woodjoint-swap`, `woodjoint-cancel` and `woodjoint-make`; exactly two selected solids and the seat
  found through `findSeat`, start figures from the seat and the thickness probe, Kind (tenon/housing/rebate), shoulders
  (one or four), length/depth, Through, gap and bottom gap; the stats line and refusal codes; Swap re-runs the seat
  search with the other tongue; Make replaces both boards by new group definitions from the joint triangles in one undo
  step and prints `wj.done.*`. Open: the SVG side picture.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 40

- `FP14.modelcraft.40`: the wood joint **solids** (0.13 MW.106 `jointSolids`): `io_m3d::woodjoint_solid` builds the tongue
  from the seat and shoulders, probes the other board's thickness, adds the tongue and cuts the pocket (gap, bottomGap,
  through), tests whether the pocket splits the board, and reports the added/removed volumes and stats; the JS
  jointSolids assertions are ported in `io-m3d/tests/wood_joint_solid.rs` (rail/leg tenon, gap, bottomGap, through,
  too-big/too-long/bad, housing, not-edge, splits, turned and far, shelf/side). Open: non-rectangular shoulders (the
  CrossSection offset is not in the kernel), the wood joint dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 39

- `FP14.modelcraft.39`: the wood joint **seat** (0.13 MW.106): `cc_m3d::woodjoint::find_seat` with flat sides (connected
  coplanar triangles and boundary loops), candidate seats, the frame and outlines, the turned-rectangle frame, the
  ambiguous/swapped tongue choice and the refusal codes apart/not-flat/overlap/open/no-swap; `SeatOps` reports the
  overlap through `ManifoldBool`; the JS findSeat assertions ported. Open: `jointSolids` and the wood joint dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 38

- `FP14.modelcraft.38`: the **Vase and pot dialog** (0.13 MW.101): `mcvase.rs`, `model.edit=vase`, `vase-cancel` and
  `vase-make`; body, height/width, foot/mouth widths, cross-section and top section (sides, rounding, star/wave),
  twist, pattern, wall/floor, drain holes (middle/ring/circle/start), foot height/inset, saucer and lid options; the
  size, thinnest/overhang/held lines; Make builds through `vase_solid` + `saucer_solid` + `lid_solid` with
  `ManifoldBool`, lifts the vase by the saucer floor and places the lid beside it, one undo step. Open: the
  drawn-profile editor, outline picking, the turnable preview canvas and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 37

- `FP14.modelcraft.37`: the vase **drain-hole cuts** (0.13 MW.101) through `ManifoldBool`: three 8 mm holes drop the
  volume, the middle + 6-hole ring at 35 mm, start angle 30, 25×10 on a 40 circle left out for neighbours, a big middle
  hole leaving the ring out, a circle beyond the floor, >25 refused, nothing-fits refused, the old forms equal to the
  new ones, plan-only unchanged, and the no-ops cut refusal; ported in `io-m3d/tests/vase_csg.rs`. Open: the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 36

- `FP14.modelcraft.36`: the vase's **saucer and lid** (0.13 MW.101): `saucer_solid` (the floor `gap` wider than the foot,
  wall/floor/rim/flare, inner and innerTop rings) and `lid_solid` (the lip inside the mouth, plate, cap, optional knob,
  solid-vase and lip-depth refusals); the JS saucer/lid assertions extended in `m3d/tests/vase.rs`. Open: the hole-cut
  CSG assertions and the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 35

- `FP14.modelcraft.35`: the **vaseSolid mesh** (0.13 MW.101): `vase_solid` with the outer rings, foot bevel/recess,
  hollow inner rings (wall offset corrected by the profile slope), patterns ribs/rings/diamond and twist, the measured
  thinnest wall against the outer skin, overhang, the drain holes planned and cut through `BoolOps`, stats and rings;
  the base mesh cases (belly/straight/ribs/diamond/foot/solid) and refusals from the JS test ported. Open: the hole-cut
  CSG assertions, saucerSolid and lidSolid, the vase dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 34

- `FP14.modelcraft.34`: the vase's **drain-hole layout** (0.13 MW.101): `normalize_holes` (current {mid, midDia, count,
  dia, circle, start} and the older {count, dia} form; count 1 is the middle hole; more than 25 refused) and
  `plan_holes` (the middle hole first, the ring every 360/count degrees from the start angle at the typed or automatic
  circle, leaving holes out with reason edge/middle/neighbour, returning the asked count, made holes, left-outs, min
  radius and circle); the JS hole-layout assertions extended in `m3d/tests/vase.rs`. Open: vaseSolid's mesh, the cut of
  the holes, saucerSolid and lidSolid.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 33

- `FP14.modelcraft.33`: the vase and pot **body profile and sections** (0.13 MW.101): `cc_m3d::vase` with BODIES,
  SECTIONS, PATTERNS, `max_rows`, the Fritsch–Carlson monotone body profile (straight/cone/barrel/belly/tulip/bottle/
  drawn with 3–12 points, points held at wall + 1 and said so), sampling at the rows and the widest control point, the
  cross-sections (round, polygon, star, wave, outline turned round its middle, twice-crossed outline refused) and
  `offset_ring` mitres; the JS body/section assertions ported. Open: vaseSolid's rings/patterns mesh, drain holes,
  saucerSolid and lidSolid.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 32

- `FP14.modelcraft.32`: the **Picture frame dialog** (0.14 MW.463): `mcpframe.rs`, `model.edit=picture-frame` (and
  `pframe`), `pframe-cancel` and `pframe-make`; the paper size choice, picture, outline, corner radius, moulding
  profile/size/edge, rabbet, overhang limit, tabs/hang/split fields; the size line and the flattened/bridge warnings;
  refusals in words; Make builds through `ManifoldBool` (tabs, hang, split) and places the frame or the four pieces laid
  apart in one undo step. Also adds the JS action aliases `picture-frame` and `grid-bin`. Open: the turnable preview
  canvas and localStorage settings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 31

- `FP14.modelcraft.31`: the **Grid bin and baseplate dialog** (0.13 MW.102): `mcgridbin.rs`, `model.edit=gridbin`,
  `gridbin-cancel` and `gridbin-make`; kinds Bin/Open box/Baseplate with their fields, the Fit page (clearance and hole
  sizes, Reset), the size line and baseplate pieces line, refusals in words; Make builds through `ManifoldBool` and
  places each solid in one undo step (group definitions from `mesh_def`, mesh over the group triangle cap), selecting
  the placed parts and printing the JS done line. Open: the turnable preview and plan canvases, saved settings,
  per-piece bed option.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 30

- `FP14.modelcraft.30`: the picture frame's **split** (0.14 MW.463 `splitFrame`): the four mitred pieces (rect/rounded,
  arch and oval cut families with their half-planes), pegs on one piece and sockets in the next cut and joined through
  `BoolOps`, the key places and radius, the pieces laid apart by the gap, split stats; the JS split test ported for all
  four outlines in `io-m3d/tests/pictureframe_split.rs`. Open: the picture frame dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 29

- `FP14.modelcraft.29`: the picture frame's **turn tabs and keyhole hanging slot** (0.14 MW.463): `frame_solid_ops` takes
  the `BoolOps` pair, `FrameSpots` reports where the recesses are, `prism`/`cylinder` cutters and `tab_spots` follow the
  JS; the CSG assertions are ported in `io-m3d/tests/pictureframe_csg.rs`. Open: `split_frame` and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 28

- `FP14.modelcraft.28`: the picture frame **base** (0.14 MW.463): `cc_m3d::pictureframe` with the nine moulding
  profiles, the section (rabbet, edge treatments, overhang flattening, self-crossing check), the four outlines with
  offsets, `frame_solid` (skin, extent, volume, stats, triangle cap), `paper_size` and `simple_polygon`; the base part
  of the JS test ported (all 180 profile × outline × edge frames, known volumes and sizes, flags, refusals). Open: turn
  tabs, the hanging keyhole and `split_frame` (the cut/join booleans), and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 27

- `FP14.modelcraft.27`: the grid bin/baseplate **solids** (0.13 MW.102): `cc_m3d::gridbin::bin_solid` and
  `baseplate_solids` behind a `BoolOps` join/cut trait (bins with lip, scoop, shelf, compartments and holes; baseplates
  with floors, holes, margins, bed splitting and tabs/sockets), stats and the JS refusal codes; the manifold wrapper
  `cc_io_m3d::gridbin_bool::ManifoldBool`; the CSG half of the JS test ported in `io-m3d/tests/gridbin_solid.rs`. Open:
  the dialog and a few remaining JS test assertions (union overlap checks, the 12×12 size-limit case).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 26

- `FP14.modelcraft.26`: the grid bin/baseplate **cutters and split** (0.13 MW.102): `split_cells` (fewest pieces to fit the
  bed, margins and tabs), `margin_of` (0–30, number or sides), `prism_yz`, `hole_skin` (magnet/screw/both holes),
  `plate_hole`, `dove` (tab and socket trapezoids) and `cell_cut` (a baseplate socket cutter); the split/margin tests
  and closed-skin checks extended in `m3d/tests/gridbin.rs`. Open: binSolid/baseplateSolids with the join/cut booleans.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 25

- `FP14.modelcraft.25`: the grid bin/baseplate **layout** (0.13 MW.102): `cc_m3d::gridbin` with the 42 mm GRID table,
  cleanFit's clamped fit values, rounded-rectangle and circle rings, the foot/socket/lip heights, half widths and levels,
  fitClearances, loft skins, volume and extent; the table/fit/ring/clearance assertions of the JS test ported. Open:
  binSolid and baseplateSolids (the join/cut booleans), plate holes/tabs and the dialog.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 24

- `FP14.modelcraft.24`: the Shapes shelf's **extras** (0.14 MW.445, lane 3): `cc_m3d::shapesextra` with the 36 letters
  and digits and their sizes, five starter models (name tag, key ring, phone stand, small house, pot) as parts with
  their placing matrices and as one picture solid, the convex picture outline (`hull2`), and My shapes in the browser
  store (clean names, clip checks, 1.5 MB cap, 60 kept, damaged entries dropped, load/keep/rename/delete); the JS
  lane-3 test ported. Open: the text3d letter solids and the shelf panel/tool.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 23

- `FP14.modelcraft.23`: the Shapes shelf **placing maths** (0.14 MW.445, lane 2): `cc_m3d::shapesplace` with the mesh
  from a recipe, the column-major placing matrix (a shape standing on a point along a normal, x following a hint,
  never mirrored), the small picture's faces (Newell normals, front faces only, shade, box fitted to 0..1) and typed
  sizes (unreadable ones named, values clamped); the JS lane-2 test ported.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 22

- `FP14.modelcraft.22`: the **Shapes shelf recipes** (0.14 MW.445, lane 1): `cc_m3d::shapeshelf` with the 42 basic,
  flat and building recipes (boxes, turned forms, frames, stars, gears, letters' flats, stairs, arches, columns,
  ziggurats, I-beams), each with its named sizes, limits and defaults; `clamp_sizes`, `make_shape` and `solid_check`
  (closed, outward, finite, no collapsed face); the JS lane-1 test ported. Open: placement math, shelf panel and the
  letters/starters/My shapes lane.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 21

- `FP14.modelcraft.21`: the ModelCraft toolbar's Modify group gains **Set face angle** and **Freehand** entries (the
  palette rows were the only way to pick them); titles come from the merged `ui.tool.*` strings.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 20

- `FP14.modelcraft.20`: the **Set face angle tool** (0.14 `face-angle-tool.js`): pick a face (a single selected face starts
  picked), the offered lowest edge or the nearest edge as hinge, pointer turn preview, click to set, or type an angle,
  pitch or change at once (a new `ToolImpl::raw_value` hook reads it before the length parser), one undo step, the
  refusal words on the message and tip lines; palette row, JS message strings in the catalog and a tool test.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 19

- `FP14.modelcraft.19`: **Set face angle** geometry (0.14 MW.505): `cc_m3d::faceangle` with angle/pitch parsing, angle
  from level, offered hinge, the plan that moves the face's corners to where the turned plane meets the neighbor planes
  at each corner, flatness/curved/coplanar/hinge checks, vanish, inside-out, edge-lost, self-crossing and solid-crossing
  refusals, and no change when refused; the JS `face-angle-test.mjs` ported. Open: the FaceAngle tool itself.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 18

- `FP14.modelcraft.18`: the **Cut list panel** (0.14 `cut-list-panel.js`) in `mccutlist.rs`: whole model or selection
  scope, settings (Look inside levels, Lumber names, sheet thickness, sheet size, stock lengths, waste, prices), the
  boards/sheets/to-buy/totals tables with notes and click-a-line-to-select, Copy (TSV), Save as CSV
  (`pending_save`), Close and Place in the model as 3D text; `model.edit=cut-list` plus `cutl-*` actions and a module
  test. Open: settings persistence under the model file's `addons.cutlist`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 17

- `FP14.modelcraft.17`: the **cut list** engine (0.14 MW.247): `cc_m3d::cutlist` with `lumber-sizes.js`'s 17 named
  sizes, `read_parts` (boxes in each part's own axes, folders, Look inside groups, hidden placements/tags, material by
  painted area), `group_parts`, `cut_report` (boards, sheet goods, board feet nominal/measured, sticks and over-length
  pieces, sheets to buy, waste, prices, totals and materials), `cut_csv` and text helpers; `cut-list-test.mjs` ported.
  Open: the Cut list panel and its settings/commands, Place text.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 16

- `FP14.modelcraft.16`: the IFC export's status line (0.14 `export-ui.js`): after an IFC export, `bc.export` lists the
  written elements as their `bc.count.*` class words and the generic elements (`mcact::ifc_export_message`, unit test).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 15

- `FP14.modelcraft.15`: variable names **complete in the value box** while typing (Tab takes the first match; a clickable
  list shows over the view; a word that reads as a unit is left alone) and the Variables panel's **Last used** column
  fills from the value box and the length fields.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 14

- `FP14.modelcraft.14`: the Freehand tool's **options panel** (Smoothing 1–10, Pull up after drawing, Snap; shown over
  the view while the tool is on, editing `Tools::freehand`) and the **Pull up hand-off**: a closed stroke with Pull up
  on hands its new face to Push/Pull (`PushTool::begin_face`, queued after the event), which then follows the pointer
  or takes a typed height.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 13

- `FP14.modelcraft.13`: the **Soften edges preview** is drawn: `model3d::scene_of_with` takes definition overrides and
  the ModelCraft view rebuilds its scene from `shadow_defs` while the panel is open, whenever the model or the angle,
  Smooth shading or Edges in one plane changes; closing the panel restores the model's own definitions.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 12

- `FP14.modelcraft.12`: **Variables and lencalc** (0.14 MW.274; also the 0.7 arithmetic `lencalc.js`): `cc_m3d::lencalc`
  (typed-length arithmetic tokenizer/parser, functions, refusal codes, Unicode nameKey), `cc_m3d::variables` (name rules,
  evalAll order and loops, lookup, closest, usedIn, add/set/rename/remove/importRows, CSV), the model's optional
  `variables` key (saved, cleaned on load, reset, undo), arithmetic and variable names in `cc_m3d_tools::units`
  `parseLength`/`parseValue` (and the km/um/yd/mi/mil suffixes), the value box and ModelCraft length fields reading the
  model's names, and the Variables panel (`mcvars.rs`; `model.edit=variables` plus `vars-*` actions; module test). The JS
  `test-variables.mjs` is ported in `m3d-tools/tests/variables.rs`. Open: the completion list/preview while typing and
  the last-used column.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 11

- `FP14.modelcraft.11`: the **Freehand tool** (0.14 `freehand-tool.js`) in `cc_m3d_tools`: press and drag on the ground,
  the moved axes or a flat face, the plane fixed by the first point, the stroke fitted (line, circle, closed or open
  smooth curve) and placed with the JS undo label and done messages, a closed curve's face selected; palette row and
  catalog strings; test `freehand_stroke_draws`. Open: the Smoothing / Pull up / Snap options panel (defaults used) and
  the Pull up hand-off to Push/Pull.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 10

- `FP14.modelcraft.10`: **Soften edges** complete in the model and panel — `cc_m3d::soften` (`soften_targets`,
  `soften_prep`, `soften_plan`, `shadow_defs`, `write_soften`) with the JS panel counts/preview/write/undo/coplanar
  tests, and `mcsoften.rs` (`model.edit=soften-edges`, `softp-apply:{deg,smooth,coplanar}`, `softp-cancel`, angle
  slider, Smooth shading, Edges in one plane, count and notes, Apply one undo step; Entity info's Slider… link; the
  selection is cleared and restored). Open: the view does not paint the preview copies yet; no mesh-object branch (the
  kernel has no mesh object).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 9

- `FP14.modelcraft.9`: the **Model report panel** (0.14 `model-report-panel.js`) in `mcmodelreport.rs`: whole model or
  captured selection scope, grouping by tag/material/component, Count hidden things, the live table with units, click a
  line to select its refs, Copy (tab-separated) and Save as CSV (`pending_save`, UTF-8 BOM), the note lines and close;
  `model.edit=model-report` plus `report-*` actions and module tests.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 8

- `FP14.modelcraft.8`: **Wrap** finished — `cc_m3d::wrap` collects the selected objects' triangles in the open group's
  coordinates and places the hull/box as one new solid face group (mesh-def, coplanar merge, closed and volume check,
  30° soften; keep or replace the originals and their dead edges), and `mcwrap.rs` is the dialog (`model.edit=wrap`,
  `wrap-apply:{shape,margin,keep}`, `wrap-cancel`) with the hull/box stats line and length margin; tests from the JS
  placement checks. Open: Wrap's toolbar/menu row and the JS mesh fallback for very large hulls.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 7

- `FP14.modelcraft.7`: Entity info's **Building class** and **Status** pickers (0.14 `building-class-ui.js`): shown for one
  or several selected groups/components under Tag, mixed/plain/none choices, `bc.*` words, one undo step per choice
  through `model.edit=class`; the `bc.cleared` status uses the plural entry; `explode-curve` matches the JS action id and
  `weld-edges` is accepted beside `weld`.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 6

- `FP14.modelcraft.6`: `model.edit=weld` and `model.edit=explode` (0.14 `soften-panel.js`'s Weld edges / Explode curve on
  the selected edges: one undo step, the selection becomes the resulting edges, the reference's status words), with
  `weld_and_explode_actions` in `mcact`'s tests.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 5

- `FP14.modelcraft.5`: `cc_m3d::weld` — Weld edges and Explode curve (0.14 MW.237 `soften-weld.js`): join end-to-end
  edges into one curve per chain (rings too), leave branches, take curve tags off whole touched curves; the JS checks
  ported; the Soften panel's planning and preview are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 4

- `FP14.modelcraft.4`: `cc_m3d::freehand` — turning a hand-drawn stroke into a line, circle or smooth curve with few
  points (0.14 MW.347 `freehand.js`), with the JS fitting test ported; the Freehand tool is open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 3

- `FP14.modelcraft.3`: `cc_m3d::hull` — the convex hull and axis-aligned box of a point cloud (0.13 MW.105
  `convex-hull.js`), ported function for function with its known-answer test; Wrap's dialog and placement are open.

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 2

- `FP14.modelcraft.2`: ModelCraft 0.14.0's English help topics (110: the 61 the 0.5 tree lacked, including the 0.12.1 and
  0.14.0 additions, and the 49 existing ones brought to the 0.14.0 text) compiled into `help_files.rs`; ModelCraft
  0.14.0's en and es-MX language catalogs merged into `assets/lang/modelcraft/` (all missing keys added: 6,979 en,
  5,814 es-MX; 0.5 keys keep their 0.5 text).

## 2026-12-14 — ModelCraft forward-port to 0.14.0: slice 1

- `FP14.modelcraft.1`: ModelCraft's **building class and status** on groups and components (0.14.0
  `building-class.js`): the 13 classes and 3 statuses, cleaned on load, saved with the placement only when set, copied
  and undone with it; IFC4 export writes the matching element (`IFCWALL` …), its `Status` in the common property set,
  its measured `BaseQuantities` (area, volume, and length/thickness/height only for upright square blocks), and a folder
  of classed groups as its groups; `export_ifc_report` returns the text and the counts.
- **Model report** (0.14.0 `model-report.js`): `cc_m3d::report` counts area, volume, groups, components, meshes, open
  shapes and loose faces by tag, material or component, with hidden handling, selection scope, inherited tags, refs and
  CSV/tab output; `model.edit=report:<by>[|count]` and `model.report` print it.
- Commands `model.edit=class:<sel>|<cls>|<status>`, lang keys `bc.*` and `mrep.*` in en and es-MX (Spanish written for
  this port), tests ported from `test-modelcraft-report.mjs` and `test-modelcraft-bclass.mjs` plus the IFC export
  checks. Plan and the remaining slices: `docs/forward-port-modelcraft-0.14.md`.
## 2026-12-13 — 0.14.2 forward-port

CadCraft 0.14.2 is a patch release; this brings over the parts of it a person using the SerenityOS programs sees. The
plan, the measured difference between the releases and what is left for later: `docs/forward-port-0.14.2.md`; open
items: `docs/gaps.md`, "Against 0.14.2". The version is 0.14.2 (`FP142.90`).

- `FP142.10` HOLENOTE (HN): one pick on a circle writes its diameter and THRU or a depth on a leader; Find equal counts
  equal holes, Several circles makes one note per size; the note follows its circle.
- `FP142.11` THREADNOTE (TN): one pick lists the metric coarse threads a circle can stand for, or takes any text, and
  writes the thread with its depth.
- `FP142.12` CBORENOTE (CBN): one pick on a hole or its counter circle writes the hole and its counterbore; the note
  follows both circles.
- `FP142.13` CSINKNOTE (CSN): the same for a countersink, with its included angle.
- `FP142.14` UPDATENOTES (UNOTES): rewrites every hole, thread, counterbore and countersink note with the drawing's
  present wording, as one undo step.
- `FP142.40`: the four note commands are in the interface's list of commands, with a drawing for the countersink
  note's icon.
- `FP142.15`: three things an independent read of the hole notes found. A new object key steps over the keys notes
  still name (a note kept by a DXF or DWG file could otherwise move onto another hole in the next session); a
  note's settings text is read up to 2,048 bytes; the pass after an edit reads only the notes that name a changed
  circle.
- `FP142.16`: in the CadCraft-only window an answer typed while a command is asking reaches the command as typed.
  Before, the first character was lost when it was a view key (a radius typed as 10 arrived as 0), and a one-word
  answer was replaced by a suggested command name (ALL at a selection went to the engine as GCPARALLEL). Both were
  so in the 0.14.0 package too.
- `FP142.20` UNITS: after Architectural or Engineering is chosen, it says that angles stay in degrees.
- `FP142.30`: Report a problem in the PRO-cad1 title bar, before Help and Settings; it opens About's report form.
- `FP142.2`: the CadCraft-only window's command line has the words of 0.12.1, 0.14.0 and 0.14.2; before, a command
  brought forward from those releases printed its key names there.
- `FP142.1`: the 353 strings 0.14.2 adds (`assets/lang/cadcraft/0.14.2/en.json`).

## 2026-12-12 — printing: the job dialog and Print to PDF (pull request 1, merged 2026-12-14)

- `cc-print` (L1, in `lib/print`): a print job's settings — queue, copies (clamped 1-999 when sent), collation, duplex, colour,
  title — and named presets, with JSON. The shape is `craft-libs`' `craft-print` (`Job`), the print dialog the Craft
  apps share so a print never goes through the system's.
- The Print dialog (`studio/ui-egui/src/printdlg.rs`, `PRINT`): copies, collate, duplex, colour and the preset row; it
  writes the sheet through the Plot dialog's output in the job's colour. Sending the job to a printer is the next
  slice (IPP over `std::net`).
- `PRINT` is a command of its own (`PLOT` no longer answers to it): `PLOT` stays the page setup's PDF.
- `SER252` (2026-12-14, after the merge): a colour chosen in the Print dialog now reaches the PDF (before, the Plot
  dialog's default "monochrome" table decided it and the choice did nothing), and a job with no colour chosen writes
  the page as `PLOT` does. Where a window has no Print dialog, `PRINT` opens the Plot dialog as it did before. Seven
  tests.
- `REPO.13`: the crate's folder is `lib/print`.

## 2026-12-12 — no "Rust test version" chip

- `FP14.97`: the chip next to the name in the app bar and on the start screen is removed, on the owner's word. The
  Start menu descriptions, the window titles of the desktop and browser programs and NOTICE keep the words.

## 2026-12-11 — the 0.14 style in every app

- `FP14.96`: under PRO-cad1 a drawing opens for editing from every way in, so CadCraft always has the layout's title
  bar and ribbon; before, an opened file or the sample was shown read-only under the old app bar. The other apps
  get the layout's title bar and a row in its skin with a File button in place of the old app bar. Seen in a
  SerenityOS guest for CadCraft (sample, a DWG, the start screen's tile), ModelCraft, BimCraft, CivilCraft,
  DetailCraft, PartCraft and MarkupCraft. What it leaves open is in `docs/gaps.md`.

## 2026-12-11 — the tree moves to the ports repository

- The tree moved from `getcadcraft/cadcraft-rust` to `getcadcraft/ports`, under `serenity/`, with its whole history:
  the same commits, authors and dates. `REPO.1` is the move itself (renames only).
- `ports/serenity` is now `tools/port` (same depth, so relative paths inside it are unchanged). The Mesa patch keeps
  two comment lines with the old path so it stays the file that was built.
- New pages: the repository's front page, `studio/`, `apps/` (state of each app, with what was and was not seen
  running in a guest) and `addons/`.
- `REPO.5`: the crates are sorted by what they belong to. `studio/` holds the programs (was `apps/`) and the
  interface crates; `apps/<app>/` holds each app's engine and file crates, and CadCraft's also the CadCraft-only
  SerenityOS program; `lib/` holds what more than one app uses. `crates/` is gone. Package names are unchanged, so
  every `cargo -p <name>` command is as before. Paths out of a crate to the workspace root gained one `../` where the
  crate is now one level deeper, and the test that reads every crate's sources for catalogue keys now walks the three
  folders and fails if it sees fewer than 40 crates.
- CI runs in `serenity/`; the manifest, the Windows installer script and the packaging helper name the new repository.
  Names used in stored data (the settings folder, the browser's recovery store) are unchanged.
- `REPO.9`: the page for `serenity/` shows only how to get CadCraft onto SerenityOS and start it there: build the
  package, install it into a disk image, start it from the Start menu or Terminal. The lines for running on Linux,
  Windows and macOS are gone from that page. Each command on it was run in a guest on 2026-12-11.
- `REPO.10`: the page said to clone and run `tools/port/release.sh`; on a machine without the one-time build setup
  that stops at once. The page now says a clone alone cannot build the package, shows
  `tools/port/provision/check.sh`, says what the setup is and that the `provision` scripts have not been run from
  nothing on the build machine, and gives the measured build from a fresh clone on a set-up machine. `release.sh`
  now says the machine is not set up and what to run, instead of only naming the missing folder.
- `REPO.11`: "Clone and run" is now the way it was run that day, command for command: copy a SerenityOS image,
  install the package into the copy, start it in QEMU with CadCraft Studio open, look at it over VNC on port 5900,
  stop it. Building the package is its own section. `e2e.py --keep` now prints where the screen is and the line that
  stops it, and no longer says it opens a drawing when it was given a command. `install-into-image.sh` no longer
  prints a `grep` error on an image without a ports database, and its summary names both programs and the version.

## 2026-12-11 — the version a person sees is 0.14.0

- `Cargo.toml` is `0.14.0`, and with it the status row, About and the report diagnostics (FP14.90). As with 0.12.1, the
  number names the release the latest forward-port was made from, not full parity with it: what was brought forward is
  the list below, and what was not is in `docs/gaps.md`. About's source line names `cadcraft-v0.14.0`.

## 2026-12-11 — 0.14.0 forward-port: drawing tools, layers, selection sets, dimensions, viewports, files, changed commands

The plan and the measured gap are in `docs/forward-port-0.14.0.md`; what each item leaves open is in `docs/gaps.md`
("Against 0.14.0"). Task ids `FP14.<n>`.

- **Drawing tools** (FP14.10–FP14.14): READYOUTLINE (ROL) and -READYOUTLINE draw a star, heart, arrow, gear outline,
  slot, cross, ring or tag from typed sizes, corners rounded to a typed radius, as closed polylines; QRCODE places a QR
  code for a text or a link as a block of hatches or outlines (Ecc, Size, Module, Margin, Outline, Invert; select a code
  and run it again to change it); TCIRCLE draws a circle, slot or rectangle round each selected text; CHAMFERNOTE (CHN)
  places a chamfer note such as 2 x 45° with one pick, on a leader or along the chamfer, and the note follows the chamfer
  when the corner changes; BOXJOINT and -BOXJOINT draw the flat panels of a laser-cut box with finger joints.
- **Layers** (FP14.20–FP14.25): LAYTRANS (LTR) and -LAYTRANS translate a drawing's layers to a standard, by equal names,
  by hand or from a saved map, in one undo step; LAYWALK and LAYWALKSEL (the model, and the counts per layer on the
  command line); KINDLAYER (LAYERBYKIND) keeps a layer for each kind of new object, in the drawing and in DXF and DWG;
  -LINETYPE (-LT); `.lin` linetype files read and written, with the eight ready text linetypes; layer filters inside
  other filters, with -LAYERFILTER Inside and the list shown as a tree.
- **Selection sets and clean-up** (FP14.30–FP14.34): SELECTIONSET / -SELECTIONSET (NAMEDSEL) name a selection, keep it
  with the drawing and call it back (Save, SElect, Add, Remove, AddTo, RemoveFrom, ReVeal, REName, Delete); -QSELECT runs
  a saved Quick select filter by name, and Q at any "Select objects" prompt does the same; CLEANUP finds ends that almost
  meet and lines almost level, plumb, parallel or square, and lists them or repairs them all in one undo step; the set
  names and saved filters travel in DXF and DWG (block `CADCRAFT_SELECTION`), readable both ways with CadCraft 0.14.0.
- **Layouts, viewports, wipeouts** (FP14.50–FP14.59): WIPEOUT (WIPE) makes a wipeout by its corners or from a closed
  polyline and keeps the Frames setting (the object and the setting: it is not painted as a wipeout yet); VPHIDE (VPH)
  and VPSHOW (VPS) hide picked objects in one viewport of a sheet and bring them back, and plots leave them out; VPLAYER
  gains Color, Linetype, LWeight and TRansparency for a layer in some viewports, listed under `?` and taken back by
  Reset; MODEL opens the model, leaving an entered viewport first; NEWLAYOUT is a command of its own.
- **Dimensions** (FP14.40–FP14.43): DIMBREAK Auto also breaks a dimension's lines where they run through text (texts,
  dimension and multileader text, text and attribute values in blocks), and gaps on one line that overlap are joined and
  counted once; DIMREBUILD (DIMRB) finds dimensions lying in the drawing as loose lines, arrow heads and numbers (from a
  PDF import or EXPLODE), lists them with any doubt, and with All makes those without a doubt into real dimensions in one
  undo step, on the drawing's layer for dimensions when it has one.
- **Files** (FP14.60–FP14.64): SVGIN (SVGIMPORT) brings an SVG or .svgz file in as lines, arcs, circles, ellipses,
  polylines and solid fills at a click, in one undo step, through a reader bounded against hostile files; Bezier curves
  are left out and counted until the drawing has splines, and no window hands the command a file yet. Backup (.bak) and
  autosave (.sv$) files are recognised by their content and read as the drawings they are, and the rules for keeping a
  backup on save are in the engine for a desktop host. The one-page web export has its model (snap points, scale, the
  page's assembly); HTMLOUT itself waits for the plot's SVG writer and the viewer.
- **Changed commands** (FP14.70): POLYGON keeps its bottom side level whatever the radius point, and takes Edge (the two
  ends of one side) and Star (centre, outer radius, inner radius); COPY takes Array (a row of n items, with Fit),
  Measure (a copy every typed distance toward a point) and Divide (copies at equal parts, with or without one on the
  end), each one undo step.
- **Prompts** (FP14.2): a question that shows options drops an option list written into its own text, as the app has
  done since 0.8; eight prompts of the 0.5 catalog showed their list twice before.
- **Studio's start screen** (FP14.94): laid out as Studio 0.14.0's hub page (`getcadcraft/studio`, tag `studio-v0.14.0`):
  the eight apps as tiles with the installed version and Open, recent files, an Open a file card, Help, and What's new
  with the update status, in two columns that become one under 1100 px. The update status is the hub's `updates.js`
  ported with its answers; this build has no updater and says so. The 382 strings that release added to the hub's
  catalog are in `assets/lang/studio/0.14.0/en.json`. Not there, because this build has no account, network client or
  shell behind it: the add-ons line and download, sign-in, cloud files, live sessions, the windows list, offline copies,
  the site's news, Connect your AI and the Settings › Studio cards.
- **After review** (FP14.93): the SVG reader charges a failed tag attempt for everything it read (a crafted file could
  cost minutes of scanning); a copy of many selection-set members no longer costs the square of their number; only the
  chamfer notes that name a changed object are written again.
- **Interface** (FP14.80–FP14.82): the new commands are on the classic toolbar, in the menus and on both ribbon styles
  where 0.14.0's tables put them, with drawings for three new icons. Their dialogs and panels are not built: each
  command asks on the command line.

## 2026-12-06 — the version a person sees is 0.12.1

- The workspace version was still `0.0.1`, and the surfaces disagreed about it: the SerenityOS status row printed
  `CadCraft 0.8.2` (the release the port started from), the desktop About printed the crate version on its name line and
  a hardcoded `0.12.1` on the edition line, and its report diagnostics carried `0.0.1`. `Cargo.toml` is now `0.12.1` and
  every surface reads it through `env!("CARGO_PKG_VERSION")` — one version, so a window cannot disagree with itself
  (SER239).

## 2026-12-05 — 0.12.1 forward-port: layers, selection, dimensions, files, plotting, parametric blocks

- **Layer states** (SER159–SER167): `LAYERSTATE`/`-LAYERSTATE` over a faithful layer-state record, one undo step per
  restore, the current layer never turned off, states carried in the drawing (block `CADCRAFT_LAYERSTATES`), the Layers
  panel's drop-down and the Layer states dialog, in 0.12.1's own words.
- **Layer filters** (SER168–SER172): `LAYERFILTER` over rules (name pattern, colour, linetype, switches), the record in
  `doc.meta.layerFilters` carried as `CADCRAFT_LAYERFILTERS`, and the Layers panel's filter bar with its match count.
- **Selection** (SER173–SER176, SER185/SER186): `WP`/`CP` typed polygons through the lasso's own tests, and selection
  cycling through overlapping objects behind a Settings switch (the engine half; the list at the pointer is window
  work).
- **Dimension edits** (SER187–SER195): associative dimensions with `DIMREASSOCIATE`/`DIMDISASSOCIATE`/`DIMTEDIT`, then
  `DIMSPACE`, `DIMJOGGED`, `DIMBREAK` (auto gaps that stay true as objects move, manual, remove), angular text placement
  and the decimal comma.
- **DXF versions** (SER179, SER181): save 2004/2007/2010/2013/2018 in text and binary, keeping objects the port does not
  model; a NUL in a string is escaped rather than replaced.
- **XDLIST / XDATA / REGAPP** (SER180/SER184): an object's extended data shown and edited, with 0.12.1's own lines,
  keywords, defaults and refusals.
- **Files round 2** (SER198–SER201): `ETRANSMIT` packs a drawing with its xrefs, pictures, underlays, fonts and plot
  styles into one zip (a hardened reader), shapefile/GeoJSON import via `GISIMPORT`, the saved view in the `*Active`
  VPORT record, and `.dwl`/`.dwl2` lock files.
- **Plotting** (SER202–SER205, SER213–SER218): named page setups carried with the drawing, STB/CTB plot style tables
  (real `.ctb`/`.stb` readers), a PDF that keeps text real and puts each layer in an optional-content group, the Plot
  dialog and page-setup manager, the preview, and multi-sheet plotting.
- **Parametric blocks** (SER206–SER207, SER210–SER211): parameters, formulas (`cc_cad::expr`), the driven geometry,
  grips and block matching, `BPARAMS`/`-BPARAMS`/`PBLOCK`, carried in `CADCRAFT_BPARAMS`.

## 2026-12-04 — the rebase onto upstream, and the 0.12.1 plan

- `serenity-port` rebased onto `getcadcraft/cadcraft-rust` `main` (`45f3fc6` → `11b1727`, 166 commits, no conflicts);
  the upstream delta is a docs file and a ci.yml added then deleted, so the tree is byte-identical
  (`SER158`).
- `docs/forward-port-0.12.1.md`: the measured delta to 0.12.1 (511 modules against 254, 394 command names against 240)
  and the ten slices.
