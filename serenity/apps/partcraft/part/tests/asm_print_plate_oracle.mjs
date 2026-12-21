// The Node oracle for the orientation / plate core of asm-print-plate.js (downRot, suggestDown, orientMesh, boxOf,
// layPlates, meshVolumeOf): prints the FNV-1a 64 hash of each case the Rust test
// `print_plate_core_matches_the_js_under_node` compares.
//   node tests/asm_print_plate_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, nextAttempt) {',
  '  try { return await nextAttempt(specifier, context); }',
  "  catch (e) { if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) return { url: 'data:text/javascript,export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true }; throw e; }",
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const K = await import(new URL('asm-print-plate.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const cube = (w, d, h) => ({
  positions: Float64Array.from([0, 0, 0, w, 0, 0, w, d, 0, 0, d, 0, 0, 0, h, w, 0, h, w, d, h, 0, d, h]),
  indices: Uint32Array.from([0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7]),
});
const prism = (pts, h) => {
  const n = pts.length, pos = [], idx = [];
  for (const z of [0, h]) for (const [x, y] of pts) pos.push(x, y, z);
  for (let i = 0; i < n; i++) { const j = (i + 1) % n; idx.push(0, j, 1 + j - 1 + 0); }
  // simple fan top and bottom plus sides, clockwise like cube
  const P = Float64Array.from(pos), I = [];
  for (let i = 1; i + 1 < n; i++) { I.push(0, i + 1, i); }
  for (let i = 1; i + 1 < n; i++) { I.push(n, n + i, n + i + 1); }
  for (let i = 0; i < n; i++) { const j = (i + 1) % n; I.push(i, j, n + j, i, n + j, n + i); }
  return { positions: P, indices: Uint32Array.from(I) };
};
const out = {};
out.downRot = [];
const dirs = [[0, -1, 0], [0, 1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0.5, 0.5, 0.7071067811865476], [0, 0, 0]];
for (const d of dirs) for (const t of [0, 1, 2, 3, 4, -1, 5]) out.downRot.push(K.downRot(d, t));
const c10 = cube(10, 10, 10), slab = cube(20, 10, 5), tall = cube(5, 30, 12);
const lshape = prism([[0, 0], [10, 0], [10, 2], [2, 2], [2, 8], [0, 8]], 3);
const tri = prism([[0, 0], [12, 0], [0, 9]], 4);
// a tilted-top wedge: a box whose top face slopes (a flat face not axis aligned)
const wedge = (() => {
  const P = [0, 0, 0, 10, 0, 0, 10, 10, 0, 0, 10, 0, 0, 0, 6, 10, 0, 3, 10, 10, 3, 0, 10, 6];
  const I = [0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
  return { positions: Float64Array.from(P), indices: Uint32Array.from(I) };
})();
const flat = (() => {
  // two coplanar triangles facing +Z (an open flat sheet)
  return { positions: Float64Array.from([0, 0, 0, 10, 0, 0, 10, 5, 0, 0, 5, 0]), indices: Uint32Array.from([0, 1, 2, 0, 2, 3]) };
})();
out.suggest = [c10, slab, tall, lshape, tri, wedge, flat].map((m) => K.suggestDown(m));
const r1 = K.downRot([0, 0, 1], 1), r2 = K.downRot([0, -1, 0], 0);
out.orient = [
  [c10, r1, 0], [c10, r1, 1], [c10, r2, 2], [slab, K.downRot([1, 0, 0], 0), 3], [wedge, K.downRot([0, 1, 0], 2), -1],
].map(([m, rot, extra]) => {
  const o = K.orientMesh(m, rot, extra);
  return { positions: Array.from(o.positions), indices: Array.from(o.indices), box: K.boxOf({ positions: o.positions, indices: o.indices }) };
});
out.lay = [
  K.layPlates([{ id: 'a', w: 50, d: 30, count: 2 }, { id: 'b', w: 30, d: 50, count: 1 }, { id: 'c', w: 100, d: 100, count: 3 }], { bedW: 220, bedD: 220, gap: 5, edge: 0 }),
  K.layPlates([{ id: 'a', w: 50, d: 30, count: 2 }, { id: 'b', w: 30, d: 50, count: 1 }, { id: 'tall', w: 10, d: 400, count: 1 }], { bedW: 220, bedD: 220, gap: 5, edge: 10 }),
  K.layPlates([{ id: 'x', w: 30, d: 40, count: 0 }, { id: 'y', w: 30, d: 40, count: -3 }, { id: 'z', w: 60, d: 60, count: 10 }], { bedW: 120, bedD: 120, gap: 2, edge: 5 }),
  K.layPlates([{ id: 'big', w: 500, d: 10, count: 1 }, { id: 'ok', w: 10, d: 500, count: 1 }], { bedW: 220, bedD: 220 }),
  K.layPlates([{ id: 'a', w: 10, d: 10, count: 1 }, { id: 'a', w: 10, d: 10, count: 1 }], { bedW: 220, bedD: 220, gap: 5, edge: 0 }),
  K.layPlates([], {}),
  K.layPlates([{ id: 'b', w: 20, d: 20, count: 1 }, { id: 'a', w: 20, d: 20, count: 2 }, { id: 'c', w: 20, d: 20, count: 1 }], { bedW: 70, bedD: 200, gap: 0, edge: 0 }),
];
out.volume = [c10, slab, tri, wedge, lshape, { positions: Float64Array.from([0, 0, 0, 10, 0, 0, 10, 10, 0, 0, 10, 0]), indices: Uint32Array.from([0, 1, 2, 0, 2, 3]) }].map((m) => K.meshVolumeOf(m));
for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
