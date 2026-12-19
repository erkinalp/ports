// The Node oracle for `asm_pack`'s voxel Packer (asm-pack3d.js): prints the FNV-1a 64 hash of the JSON of each case the
// Rust test `packer_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_pack_oracle.mjs /path/to/js-apps/partcraft/app/asm-pack3d.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-pack3d.js', import.meta.url));
const K = await import(pathToFileURL(jsArg).href);
const { packVolume, restorePacker, fillWith, violations, movePlaced, rotationsFor, zUpMesh, orient } = K;

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const cube = (w, d, h) => ({
  positions: Float64Array.from([0, 0, 0, w, 0, 0, w, d, 0, 0, d, 0, 0, 0, h, w, 0, h, w, d, h, 0, d, h]),
  indices: Uint32Array.from([0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7]),
});
const LP = [[0, 0], [4, 0], [4, 1], [1, 1], [1, 4], [0, 4]];
const lprism = (h = 2) => {
  const pos = [];
  for (const z of [h, 0]) for (const [x, y] of LP) pos.push(x, y, z);
  const idx = [];
  const top = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
  for (const t of top) idx.push(t[0], t[1], t[2]);
  for (const t of top) idx.push(t[0] + 6, t[2] + 6, t[1] + 6);
  for (let i = 0; i < 6; i++) {
    const j = (i + 1) % 6;
    idx.push(6 + i, 6 + j, j, 6 + i, j, i);
  }
  return { positions: Float64Array.from(pos), indices: Uint32Array.from(idx) };
};
const tetra = () => ({
  positions: Float64Array.from([0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 2]),
  indices: Uint32Array.from([0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3]),
});
const optsOf = (o) => ({ box: [200, 200, 200], gap: 2, turn: 'all', tighten: true, ...o });
const summaryOf = (r) => ({ placed: r.placed, notFitted: r.notFitted, height: r.height, volume: r.volume, filled: r.filled, box: r.box, gap: r.gap, cell: r.cell });
const recs = (pk) => pk.placed.map((q) => ({ id: q.id, copy: q.copy, rot: q.rot, lo: q.lo, hi: q.hi }));

const L = lprism(2);
const piecesA = [
  { id: 'p1', copy: 1, mesh: cube(10, 10, 10) },
  { id: 'p1', copy: 2, mesh: cube(10, 10, 10) },
  { id: 'p1', copy: 3, mesh: cube(10, 10, 10) },
  { id: 'p2', copy: 1, mesh: cube(20, 10, 10) },
  { id: 'p3', copy: 1, mesh: cube(10, 20, 30) },
];
const rA = packVolume(piecesA, optsOf({ box: [60, 60, 60], gap: 2, turn: 'up' }));
console.log('blocks_up', hash(JSON.stringify(summaryOf(rA))));
const rB = packVolume(piecesA, optsOf({ box: [60, 60, 60], gap: 2, turn: 'all' }));
console.log('blocks_all', hash(JSON.stringify(summaryOf(rB))));

const rC = packVolume(
  [
    { id: 'p1', copy: 1, mesh: cube(10, 10, 10) },
    { id: 'p1', copy: 2, mesh: cube(10, 10, 10) },
    { id: 'p2', copy: 1, mesh: L },
    { id: 'p2', copy: 2, mesh: L },
    { id: 'p3', copy: 1, mesh: tetra() },
  ],
  optsOf({ box: [30, 30, 30], gap: 2, turn: 'up' }),
);
console.log('shaped', hash(JSON.stringify(summaryOf(rC))));

const rD = packVolume(
  [
    ...Array.from({ length: 8 }, (_, i) => ({ id: 'p1', copy: i + 1, mesh: cube(10, 10, 10) })),
    { id: 'p2', copy: 1, mesh: cube(30, 10, 10) },
    { id: 'p3', copy: 1, mesh: cube(12, 12, 12) },
  ],
  optsOf({ box: [20, 20, 20], gap: 1, turn: 'up' }),
);
console.log('too_big_full', hash(JSON.stringify(summaryOf(rD))));

let t = 0;
const rE = packVolume(
  Array.from({ length: 4 }, (_, i) => ({ id: 'p1', copy: i + 1, mesh: cube(10, 10, 10) })),
  { ...optsOf({ box: [50, 50, 50], gap: 2, turn: 'none' }), timeMs: 15, now: () => { t += 10; return t; } },
);
console.log('time', hash(JSON.stringify(summaryOf(rE))));

let k = 0;
const rStop = packVolume(
  Array.from({ length: 3 }, (_, i) => ({ id: 'p1', copy: i + 1, mesh: cube(10, 10, 10) })),
  { ...optsOf({ box: [50, 50, 50], gap: 2, turn: 'none' }), stop: () => { k += 1; return k >= 2; } },
);
console.log('stop', hash(JSON.stringify(summaryOf(rStop))));

const progress = [];
packVolume(Array.from({ length: 6 }, (_, i) => ({ id: 'p1', copy: i + 1, mesh: cube(10, 10, 10) })), {
  ...optsOf({ box: [50, 50, 50], gap: 2, turn: 'none' }),
  onProgress: (done, total, n) => progress.push([done, total, n]),
});
console.log('progress', hash(JSON.stringify(progress)));

const meshes = new Map([['p1', cube(10, 10, 10)], ['p2', cube(20, 10, 10)], ['p3', cube(10, 10, 10)]]);
const base = packVolume(
  [{ id: 'p1', copy: 1, mesh: meshes.get('p1') }, { id: 'p2', copy: 1, mesh: meshes.get('p2') }],
  optsOf({ box: [50, 50, 50], gap: 2, turn: 'up' }),
);
const pk = restorePacker(optsOf({ box: [50, 50, 50], gap: 2, turn: 'up' }), meshes, base.placed, base.cell);
const added = fillWith(pk, { id: 'p1', mesh: meshes.get('p1') }, 2, 10);
console.log('restore_fill', hash(JSON.stringify({ placed: recs(pk), added: added.map((q) => ({ id: q.id, copy: q.copy, rot: q.rot, lo: q.lo, hi: q.hi })), cell: pk.cell, points: pk.points })));

const pk2 = restorePacker(optsOf({ box: [50, 50, 50], gap: 2, turn: 'up' }), meshes, base.placed, base.cell);
movePlaced(pk2, 0, { rot: -1 });
movePlaced(pk2, 1, { lo: [5, 5, 5] });
console.log('move_viol', hash(JSON.stringify({ placed: recs(pk2), bad: violations(pk2), rots: pk2.rots })));

const pk3 = restorePacker(optsOf({ box: [50, 50, 50], gap: 2, turn: 'up' }), meshes, base.placed, 1);
console.log('restore_cell', hash(JSON.stringify({ cell: pk3.cell, reach: pk3.reach, placed: recs(pk3), bad: violations(pk3) })));

const meshesC = new Map([['p2', L], ['p3', tetra()]]);
const baseC = packVolume(
  [{ id: 'p2', copy: 1, mesh: L }, { id: 'p3', copy: 1, mesh: tetra() }],
  optsOf({ box: [30, 30, 30], gap: 2, turn: 'up' }),
);
const pkC = restorePacker(optsOf({ box: [30, 30, 30], gap: 2, turn: 'up' }), meshesC, baseC.placed, baseC.cell);
const badC0 = violations(pkC);
movePlaced(pkC, 1, { lo: [0, 0, 0] });
const badC1 = violations(pkC);
console.log('shaped_viol', hash(JSON.stringify({ bad0: badC0, bad1: badC1, placed: recs(pkC) })));

console.log('rot_all', hash(JSON.stringify(rotationsFor('all'))));
console.log('rot_up', hash(JSON.stringify(rotationsFor('up'))));
console.log('rot_none', hash(JSON.stringify(rotationsFor('none'))));
console.log('zup', hash(JSON.stringify(Array.from(zUpMesh(L).positions))));
const o = orient(L, rotationsFor('all')[5]);
console.log('orient', hash(JSON.stringify({ positions: Array.from(o.positions), size: o.size, volume: o.volume, indices: Array.from(o.indices) })));
