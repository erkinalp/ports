// The Node oracle for cc-manifold's `CrossSection::Offset` and `Manifold::Slice` (manifold-3d 3.5.4 wasm):
//   node tests/offset_slice_oracle.mjs <path to manifold-3d/manifold.js> > tests/offset_slice.json
// Writes each case's polygons rounded to 6 decimals (the Rust test `tests/offset_slice.rs` compares them).
const manArg = process.argv[2];
if (!manArg) {
  console.error('usage: node offset_slice_oracle.mjs <path to manifold-3d/manifold.js>');
  process.exit(2);
}
const wasmMod = (await import(manArg.startsWith('/') ? new URL('file://' + manArg).href : manArg)).default;
const M = await wasmMod();
M.setup();
const r6 = (x) => Math.round(x * 1e6) / 1e6;
const dump = (cs) => cs.toPolygons().map((p) => p.map(([x, y]) => [r6(x), r6(y)]));
const out = {};
const sq = M.CrossSection.square([10, 10], false);
out.sq_round2 = dump(sq.offset(2, 'Round'));
out.sq_miter2 = dump(sq.offset(2, 'Miter'));
out.sq_miter_d = dump(sq.offset(-2, 'Miter'));
out.sq_square2 = dump(sq.offset(2, 'Square'));
out.sq_round_d = dump(sq.offset(-1.5, 'Round', 2, 16));
const outer = new M.CrossSection([[[0, 0], [20, 0], [20, 20], [0, 20]]], 'Positive');
const inner = new M.CrossSection([[[5, 5], [15, 5], [15, 15], [5, 15]]], 'Positive');
const ring = outer.subtract(inner);
out.ring_round1 = dump(ring.offset(1, 'Round', 2, 16));
out.ring_miter1 = dump(ring.offset(1, 'Miter'));
out.circle_round = dump(M.CrossSection.circle(5, 0).offset(1.5, 'Round', 2, 32));
out.rot_round = dump(sq.rotate(30).offset(2, 'Round', 2, 24));
out.sq_zero = dump(sq.offset(0, 'Round'));
out.sq_round_auto = dump(sq.offset(3, 'Round'));
const box = M.Manifold.cube([10, 20, 30], true);
const sl = (m, h) => dump(m.slice(h));
out.cube_slice0 = sl(box, 0);
out.cube_slice5 = sl(box, 5);
out.cube_slice_top = sl(box, 15);
out.sphere_slice = sl(M.Manifold.sphere(10, 16), 2);
const L = M.Manifold.extrude([[[0, 0], [10, 0], [10, 3], [3, 10], [0, 10]]], 5);
out.L_slice = sl(L, 1);
out.one_round = dump(M.CrossSection.circle(2, 12).offset(1, 'Round', 2, 16));
console.log(JSON.stringify(out));
