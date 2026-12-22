// The Node oracle for `asm_simplify` (asm-simplify.js): prints the FNV-1a 64 hash of the JSON of each case the Rust
// test `simplify_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_simplify_oracle.mjs /path/to/js-apps/partcraft/app/asm-simplify.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-simplify.js', import.meta.url));
const T = await import(pathToFileURL(jsArg).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const CUBE_POS = [0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 1, 1, 1, 0, 1, 1];
const CUBE_IDX = [0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
const cube = (w, d, h, x = 0, y = 0, z = 0) => ({
  positions: CUBE_POS.map((v, i) => (i % 3 === 0 ? v * w + x : i % 3 === 1 ? v * d + y : v * h + z)),
  indices: CUBE_IDX.slice(),
});
const hollowCube = () => {
  const o = cube(10, 10, 10);
  const i = cube(4, 4, 4, 3, 3, 3);
  const idx = [];
  for (let t = 0; t < i.indices.length; t += 3) idx.push(i.indices[t] + 8, i.indices[t + 2] + 8, i.indices[t + 1] + 8);
  return { positions: o.positions.concat(i.positions), indices: o.indices.concat(idx) };
};
const openCube = () => ({ positions: cube(10, 10, 10).positions, indices: cube(10, 10, 10).indices.slice(0, 33) });
const dupCube = () => {
  const c = cube(10, 10, 10);
  const pos = c.positions.concat(c.positions.map((v) => v + 0.0002));
  const idx = c.indices.concat(c.indices.map((v) => v + 8));
  return { positions: pos, indices: idx };
};
const flapMesh = () => ({
  positions: [0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0],
  indices: [0, 1, 2, 0, 2, 1],
});
const unusedVertex = () => ({ positions: cube(10, 10, 10).positions.concat([99, 99, 99]), indices: cube(10, 10, 10).indices.slice() });
const inst = (id, mesh, partId = 'p1', name = id, color = '#ff0000') => ({ id, partId, name, color, positions: mesh.positions, indices: mesh.indices });

const normMesh = (m) => ({ positions: Array.from(m.positions), indices: Array.from(m.indices) });
const normInner = (r) => ({ positions: Array.from(r.positions), indices: Array.from(r.indices), hollows: r.hollows, open: r.open });
const normKept = (k) => ({ id: k.id, partId: k.partId, name: k.name, color: k.color, positions: Array.from(k.positions), indices: Array.from(k.indices), open: k.open });
const normSimple = (r) => ({
  kept: r.kept.map(normKept),
  left: r.left.map((l) => ({ id: l.id, name: l.name, why: l.why })),
  stats: {
    partsBefore: r.stats.partsBefore, partsAfter: r.stats.partsAfter, trisBefore: r.stats.trisBefore, trisAfter: r.stats.trisAfter,
    bboxBefore: r.stats.bboxBefore, bboxAfter: r.stats.bboxAfter, hollows: r.stats.hollows, open: r.stats.open,
    resolves: r.stats.resolves, looked: r.stats.looked,
  },
});

const out = {};
out.consts = { PICTURE: T.PICTURE, MIN_PIXELS: T.MIN_PIXELS, WELD: T.WELD, DIRECTIONS: T.DIRECTIONS };

const emptyMesh = { positions: [], indices: [] };
out.boxOf = [
  T.boxOf([cube(10, 10, 10)]),
  T.boxOf([emptyMesh]),
  T.boxOf([unusedVertex()]),
  T.boxOf([cube(10, 10, 10), cube(2, 2, 2, 20, 0, 0)]),
];

const seenNorm = (insts, size) => {
  const r = T.seenFrom(insts, { size });
  return {
    seen: insts.filter((i) => r.seen.has(i.id)).map((i) => i.id),
    pixels: insts.map((i) => [i.id, r.pixels.get(i.id)]),
    resolves: r.resolves,
  };
};
const instsSf = [inst('a', cube(10, 10, 10), 'p1', 'Outer'), inst('b', cube(3, 3, 3, 3, 3, 3), 'p2', 'Inner'), inst('c', cube(10, 10, 10, 30, 0, 0), 'p3', 'Far')];
out.seenFrom64 = seenNorm(instsSf, 64);
out.seenFrom32 = seenNorm(instsSf, 32);
out.seenFrom16 = seenNorm([inst('a', cube(10, 10, 10), 'p1', 'Outer'), inst('tiny', cube(0.2, 0.2, 0.2, 0.5, 0.5, 0.5), 'p2', 'Tiny')], 16);
out.seenFromEmpty = seenNorm([], 64);

out.weld = [
  normMesh(T.weld(dupCube())),
  normMesh(T.weld(dupCube(), 1e-6)),
  normMesh(T.weld(cube(10, 10, 10))),
  normMesh(T.weld(flapMesh())),
  normMesh(T.weld({ positions: [], indices: [] })),
];

out.innerShells = [
  normInner(T.innerShells(hollowCube())),
  normInner(T.innerShells(hollowCube(), { weld: false })),
  normInner(T.innerShells(hollowCube(), { drop: false })),
  normInner(T.innerShells(openCube())),
  normInner(T.innerShells(cube(10, 10, 10))),
  normInner(T.innerShells(flapMesh())),
];

const instsSimp = [inst('a', cube(10, 10, 10), 'p1', 'Outer'), inst('b', cube(3, 3, 3, 3, 3, 3), 'p2', 'Inner'), inst('c', cube(10, 10, 10, 30, 0, 0), 'p3', 'Far'), inst('d', hollowCube(), 'p4', 'Hollow'), inst('e', openCube(), 'p5', 'Open'), inst('s', cube(0.5, 0.5, 0.5, 60, 0, 0), 'p6', 'Small')];
out.simplify = [
  normSimple(T.simplify(instsSimp, { size: 64 })),
  normSimple(T.simplify(instsSimp, { size: 64, hidden: false })),
  normSimple(T.simplify(instsSimp, { size: 64, smallerThan: 5 })),
  normSimple(T.simplify(instsSimp, { size: 64, hollows: false })),
  normSimple(T.simplify([], { size: 64 })),
  normSimple(T.simplify([inst('h', hollowCube(), 'p1', 'Hollow')], { size: 32 })),
];

const steps = (insts, opts) => {
  const g = T.simplifySteps(insts, opts);
  const yields = [];
  for (;;) { const s = g.next(); if (s.done) return { yields, result: normSimple(s.value) }; yields.push(s.value); }
};
out.stepsHidden = steps(instsSimp, { size: 64 });
out.stepsNoHidden = steps(instsSimp, { size: 64, hidden: false });
out.stepsEmpty = steps([], { size: 32 });

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
