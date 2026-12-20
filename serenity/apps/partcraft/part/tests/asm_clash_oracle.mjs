// The Node oracle for `asm_clearance`'s check (asm-clearance.js): prints the FNV-1a 64 hash of the JSON of each case
// the Rust test `clash_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_clash_oracle.mjs /path/to/js-apps/partcraft/app/asm-clearance.js
// checkClearance / clashPoints need manifold-3d (not in the read-only app copy) and are tested in Rust with cc-manifold.
import { register } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';

const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  '  catch (e) {',
  "    if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) {",
  "      return { url: 'data:text/javascript,export const MANUFACTURERS=[];export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true };",
  '    }',
  '    throw e;',
  '  }',
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-clearance.js', import.meta.url));
const appDir = new URL('./', pathToFileURL(jsArg));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const K = await import(pathToFileURL(jsArg).href);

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
  mesh: {
    positions: CUBE_POS.map((v, i) => (i % 3 === 0 ? v * w + x : i % 3 === 1 ? v * d + y : v * h + z)),
    indices: CUBE_IDX.slice(),
  },
});
const tetra = () => ({ mesh: { positions: [0, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 2], indices: [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3] } });
const IDENT = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const tr = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const rotZ90 = (x, y, z) => [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, x, y, z, 1];

const A = cube(10, 10, 10);
const B = cube(10, 10, 10);
const C = cube(10, 10, 10, 0.1, 0.2, 0.3);

const out = {};
out.touchTol = K.TOUCH_TOL;
out.closest = [
  K.closestPoints(A, IDENT, B, tr(15, 0, 0), 0),
  K.closestPoints(A, IDENT, B, tr(14.5, 3, 2), 0),
  K.closestPoints(A, IDENT, B, tr(12, 0, 0), 2),
  K.closestPoints(A, IDENT, tetra(), tr(0, 0, 6), 0),
  K.closestPoints(A, IDENT, B, rotZ90(15, 0, 0), 0),
  K.closestPoints(C, tr(1, 2, 3), B, tr(20, 2, 3), 0),
  K.closestPoints(A, IDENT, B, tr(5, 0, 0), 0),
  K.closestPoints({}, IDENT, B, IDENT, 0),
  K.closestPoints(A, IDENT, { mesh: null }, IDENT, 0),
];

const asmView = {
  clashFilter: { hide: ['touch'], pairs: [['i1', 'i3']] },
  instances: [],
};
const result = {
  rows: [
    { a: 'i1', b: 'i2', distance: 0.5, pointA: [1, 2, 3], pointB: [1.5, 2, 3], gap: 1 },
    { a: 'i1', b: 'i3', distance: 0.2, pointA: [0, 0, 0], pointB: [0.2, 0, 0], gap: 1 },
    { a: 'i2', b: 'i4', distance: 0.1, pointA: [0, 0, 0], pointB: [0, 0, 0.1], gap: 1 },
  ],
  touching: [
    { a: 'i1', b: 'i5', volume: 1, kind: 'overlap' },
    { a: 'i1', b: 'i6', volume: 0, kind: 'touch' },
    { a: 'i2', b: 'i7', volume: 0, kind: 'thread' },
    { a: 'i3', b: 'i1', volume: 2, kind: 'overlap' },
  ],
  checked: 5,
  skipped: [],
};
out.viewClearance = K.viewClearance(asmView, result);

const rows = [
  { a: 'i1', b: 'i2', kind: 'clearance', value: 0.123456789, at: [-1.2345678, 0, -0] },
  { a: 'i2', b: 'i4', kind: 'touch', value: 0, at: null },
  { a: 'i3', b: 'i5', kind: 'overlap', value: 12.5, at: [1, 2, 3] },
  { a: 'i4', b: 'i6', kind: 'thread-depth', value: null, at: [NaN, Infinity, 1e-9] },
  { a: 'i5', b: 'i7', kind: 'thread', value: -5.1234567, at: [-0.0000004, 2.0000009, 3] },
];
out.csvPlain = K.csvText(rows);
out.csvNames = K.csvText(rows, (id) => ({ i1: 'Bolt, M8', i2: 'Nut "big"', i3: '=1+1', i4: '-4', i5: 'a,b' }[id] || id));

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
