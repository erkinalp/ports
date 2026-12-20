// The Node oracle for `asm_pack_ops` (asm-pack-ops.js): prints the FNV-1a 64 hash of the JSON of each case the Rust
// test `pack_op_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_pack_ops_oracle.mjs /path/to/js-apps/partcraft/app/asm-pack-ops.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-pack-ops.js', import.meta.url));
const appDir = new URL('./', pathToFileURL(jsArg));
const W = await import(new URL('worker-ops.js', appDir).href);
await import(pathToFileURL(jsArg).href);
const op = W.OPS.packVolume;

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const cube = (w, d, h) => ({
  positions: [0, 0, 0, w, 0, 0, w, d, 0, 0, d, 0, 0, 0, h, w, 0, h, w, d, h, 0, d, h],
  indices: [0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7],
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
  return { positions: pos, indices: idx };
};
const tetra = () => ({ positions: [0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 2], indices: [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3] });

const out = {};
const run = (pieces, opts) => {
  const msgs = [];
  const r = op({ pieces, opts }, { progress: (m) => msgs.push(m) });
  return [r, msgs];
};

out.pair = run(
  [{ id: 'p1', copy: 1, ...cube(10, 10, 10) }, { id: 'p2', copy: 1, ...cube(20, 10, 10) }],
  { box: [60, 60, 60], gap: 2, turn: 'up' },
);
out.shaped = run(
  [
    { id: 'p1', copy: 1, ...cube(10, 10, 10) },
    { id: 'p1', copy: 2, ...cube(10, 10, 10) },
    { id: 'p2', copy: 1, ...lprism(2) },
    { id: 'p2', copy: 2, ...lprism(2) },
    { id: 'p3', copy: 1, ...tetra() },
  ],
  { box: [30, 30, 30], gap: 2, turn: 'up' },
);
out.toobig = run(
  [{ id: 'p1', copy: 1, ...cube(30, 30, 30) }, { id: 'p2', copy: 1, ...cube(10, 10, 10) }],
  { box: [20, 20, 20], gap: 1, turn: 'none' },
);
out.full = run(
  Array.from({ length: 30 }, (_, i) => ({ id: 'p1', copy: i + 1, ...cube(10, 10, 10) })),
  { box: [30, 30, 30], gap: 2, turn: 'none' },
);
out.empty = run([], { box: [60, 60, 60], gap: 2, turn: 'up' });
out.defaultOpts = run([{ id: 'p1', copy: 1, ...cube(10, 10, 10) }, { id: 'p2', copy: 1, ...cube(20, 10, 10) }], {});
out.wallTighten = run(
  [
    { id: 'p1', copy: 1, ...cube(10, 10, 10) },
    { id: 'p1', copy: 2, ...cube(10, 10, 10) },
    { id: 'p2', copy: 1, ...cube(20, 10, 10) },
    { id: 'p2', copy: 2, ...lprism(2) },
  ],
  { box: [50, 50, 50], gap: 3, wallGap: 1, turn: 'all', tighten: false, timeMs: 0 },
);
out.copySort = run(
  [
    { id: 'p1', copy: 2, ...cube(10, 10, 10) },
    { id: 'p1', copy: 1, ...cube(10, 10, 10) },
    { id: 'p2', copy: 3, ...cube(20, 10, 10) },
    { id: 'p2', copy: 1, ...cube(20, 10, 10) },
    { id: 'p2', copy: 2, ...cube(20, 10, 10) },
    { id: 'p3', copy: 1, ...cube(5, 5, 5) },
  ],
  { box: [60, 60, 60], gap: 2, turn: 'all' },
);

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
