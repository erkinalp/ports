// The Node oracle for kerfbend.js and deform-body.js (0.14 MW.184 / MW.288): prints the FNV-1a 64 hash of each case
// the Rust tests in `kerfbend.rs` and `deform_body.rs` compare.
//   node tests/asm_part_kerfbend_deform_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  "  catch (e) { if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) return { url: 'data:text/javascript,export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true }; throw e; }",
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const P = await import(new URL('part.js', appDir).href);
const S = await import(new URL('sketch.js', appDir).href);
const K = await import(new URL('kerfbend.js', appDir).href);
const D = await import(new URL('deform-body.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const r9 = (x) => +x.toFixed(9);
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const F = 'f1.face:top';
const readFeat = (feat) => {
  try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }).features[1]; }
  catch (e) { return { error: e.message }; }
};
const readPart = (feat) => { try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }); } catch (e) { return { error: e.message }; } };

out.kconsts = {
  KINDS: K.KERF_KINDS, SIZE_BY: K.KERF_SIZE_BY, MAX_CUTS: K.MAX_CUTS, MAX_SLOTS: K.MAX_SLOTS, THIN_LAND: K.THIN_LAND,
  BASE: K.KERFBEND_BASE, DEFAULTS: K.KERFBEND_DEFAULTS.kerfbend(), LABEL: P.FEATURE_LABELS.kerfbend,
};
const kd = (extra) => ({ ...K.KERFBEND_DEFAULTS.kerfbend(), ...extra });
out.kproblems = [
  kd({}), kd({ kind: 'x' }), kd({ start: 5 }), kd({ start: null }), kd({ start: -1 }), kd({ bendAngle: 0 }), kd({ bendAngle: 361 }),
  kd({ sizeBy: 'x' }), kd({ kerf: 0 }), kd({ skin: 0 }), kd({ radius: 0 }), kd({ sizeBy: 'length', length: 0 }),
  kd({ kind: 'slots', slotKerf: 0 }), kd({ kind: 'slots', length: 0 }), kd({ kind: 'slots', rowSpacing: 0.1, slotKerf: 0.2 }),
  kd({ kind: 'slots', length: 0.1, slotKerf: 0.2 }), kd({ kind: 'slots', slotLength: 0 }), kd({ kind: 'slots' }),
].map((f) => K.kerfbendProblem(f));
out.saw = [
  [kd({}), 3], [kd({ bendAngle: 45, kerf: 1.5, skin: 1 }), 3], [kd({ bendAngle: 180, radius: 20, kerf: 2, skin: 0.5 }), 4],
  [kd({ sizeBy: 'length', length: 60, bendAngle: 90 }), 5], [kd({ skin: 3 }), 3], [kd({ skin: 4 }), 3],
  [kd({ kerf: 0.01, bendAngle: 360 }), 10], [kd({ bendAngle: 1, radius: 1000, kerf: 3, skin: 1 }), 10],
  [kd({ sizeBy: 'length', length: 0.5, bendAngle: 120 }), 10], [kd({ kind: 'x' }), 3], [kd({ radius: 0 }), 3],
  [kd({ sizeBy: 'length', length: 200, bendAngle: 90, kerf: 5, skin: 1 }), 4],
].map(([f, t]) => K.sawNumbers(f, t));
out.sawCenters = [K.sawNumbers(kd({}), 3), K.sawNumbers(kd({ bendAngle: 180, radius: 20, kerf: 2, skin: 0.5 }), 4)].map((n) => K.sawCenters(n));
out.slotLayout = [
  [kd({ kind: 'slots' }), 0, 50], [kd({ kind: 'slots', length: 120, slotLength: 30, gap: 6, rowSpacing: 8, slotKerf: 2 }), 0, 80],
  [kd({ kind: 'slots', length: 60, slotLength: 40, gap: 5, rowSpacing: 5, slotKerf: 0.2 }), -10, 40],
  [kd({ kind: 'slots', length: 100000, slotLength: 10, gap: 1, rowSpacing: 1, slotKerf: 1 }), 0, 200000],
  [kd({ kind: 'slots', length: 25, slotLength: 15, gap: 3, rowSpacing: 4, slotKerf: 1 }), 0, 25],
].map(([f, a, b]) => K.slotLayout(f, a, b));
out.wrap = [
  [-5, 1, { length: 20, angle: Math.PI / 2, radius: 10 }], [0, 2, { length: 20, angle: Math.PI / 2, radius: 10 }],
  [10, -1, { length: 20, angle: Math.PI / 2, radius: 10 }], [20, 0, { length: 20, angle: 1, radius: 30 }],
  [25, 3, { length: 20, angle: 1, radius: 30 }], [7.5, -2.5, { length: 15, angle: -0.7, radius: 8 }],
].map(([s, h, o]) => K.wrapPoint(s, h, o).map(r9));
const meshB = { positions: new Float64Array([0, 0, 0, 10, 0, 0, 0, 2, 0, 10, 2, 0]), indices: new Uint32Array([0, 1, 2, 1, 3, 2]) };
const B = { o: [1, 0, 0], u: [1, 0, 0], n: [0, 1, 0], length: 6, angle: 0.8, radius: 9 };
out.bent = [K.bentTriangles(meshB, B, 6).map(r9), K.bentTriangles(meshB, B, 72).map(r9), K.bentTriangles({ positions: new Float64Array([2, -1, 3, 2, 3, 3, 5, -2, 1]), indices: new Uint32Array([0, 2, 1]) }, { o: [0, 0, 0], u: [1, 0, 0], n: [0, 0, 1], length: 4, angle: 1.2, radius: 5 }, 5).map(r9)];

const kbase = { id: 'f2', type: 'kerfbend', name: 'KerfBend1', faces: [{ name: F }] };
out.kread = [
  kbase,
  { ...kbase, edge: { faces: [F, 'f1.face:right'] }, across: true, flip: true, kind: 'saw', start: 12, bendAngle: 45, sizeBy: 'length', length: 60, kerf: 2, skin: 1, radius: 50, slotLength: 20, gap: 3, rowSpacing: 4, slotKerf: 0.5 },
  { ...kbase, kind: 'slots', start: null, across: false, flip: 1 },
  { ...kbase, faces: [{ name: F, at: [1, 2, 3] }], edge: { faces: [F, 'f1.face:right'], at: [4, 5, 6] } },
  { ...kbase, faces: [] }, { ...kbase, faces: [{ name: F }, { name: F }] }, { ...kbase, faces: [{ name: 'x' }] }, { ...kbase, faces: [null] }, { ...kbase, faces: 'x' },
  { ...kbase, edge: { faces: [F] } }, { ...kbase, edge: { faces: [F, 'f9.face:top'] } }, { ...kbase, edge: { faces: [F, 'f1.face:right'], at: [1, 2] } }, { ...kbase, edge: null },
  { ...kbase, kind: 'bad' }, { ...kbase, bendAngle: 0 }, { ...kbase, start: -1 }, { ...kbase, sizeBy: 'bad' }, { ...kbase, kerf: 0 },
  { ...kbase, sizeBy: 'length', length: 0 }, { ...kbase, kind: 'slots', rowSpacing: 0.1, slotKerf: 0.2 }, { ...kbase, kind: 'slots', length: 0 },
  { ...kbase, radius: null }, { ...kbase, bendAngle: null }, { ...kbase, start: null, kind: 'slots' },
  { ...kbase, kind: null },
].map(readFeat);
out.kdeps = [
  P.dependsOn(readPart(kbase).features[1]),
  P.dependsOn(readPart({ ...kbase, edge: { faces: [F, 'f1.face:right'] } }).features[1]),
  K.usesKerfbend({ features: [kbase] }), K.usesKerfbend({ features: [] }),
];

out.dconsts = {
  KINDS: D.DEFORM_KINDS, BASE: D.DEFORM_BASE, DEFAULTS: D.DEFORM_DEFAULTS.deform(), MAX_TRIS: D.DEFORM_MAX_TRIS,
  AMOUNT: D.DEFORM_AMOUNT, LABEL: P.FEATURE_LABELS.deform,
};
const dd = (extra) => ({ ...D.DEFORM_DEFAULTS.deform(), ...extra });
out.dproblems = [
  dd({}), dd({ kind: 'x' }), dd({ lo: -1e6 }), dd({ hi: 1e6 }), dd({ lo: 10, hi: 10 }), dd({ lo: 20, hi: 10 }),
  dd({ amount: 4000 }), dd({ kind: 'bend', amount: 400 }), dd({ kind: 'taper', amount: 0.001 }), dd({ kind: 'bulge', amount: 101 }),
  dd({ kind: 'stretch', amount: 0.5 }), dd({ turn: 4000 }), dd({ fineness: 1e-4 }), dd({ fineness: 1e5 + 1 }), dd({ fineness: 0 }),
  dd({ fineness: undefined, turn: undefined }), dd({ kind: 'stretch', amount: 100 }), dd({ kind: 'taper', amount: 100 }),
  dd({ kind: 'bend', amount: -350 }), dd({ kind: 'twist', amount: 3600, turn: -3600 }),
].map((f) => D.deformProblem(f));
out.frames = [[[0, 0, 1], 0], [[1, 0, 0], 0], [[0, 1, 0], 0], [[0.4, 0.7, -0.2], 30], [[1, 1, 1], -45], [[0, 0, 0], 0], [[0, 0, -1], 90], [[3, 0, 0], 180]].map(([a, t]) => D.deformFrame(a, t));
const grid = (lo, hi) => {
  const p = [];
  for (const s of [lo - 5, lo, lo + (hi - lo) * 0.25, lo + (hi - lo) * 0.5, lo + (hi - lo) * 0.9, hi, hi + 3]) for (const a of [-2, 0, 3.5]) for (const b of [0, 1.25]) p.push([s, a, b]);
  return p;
};
const mapCase = (o) => {
  const m = D.deformMap(o);
  return grid(o.lo, o.hi).map(([s, a, b]) => m(s, a, b).map(r9));
};
out.maps = [
  ['twist', { kind: 'twist', lo: 0, hi: 10, amount: 90, symmetric: false }],
  ['twist_sym', { kind: 'twist', lo: -2, hi: 8, amount: -180, symmetric: true }],
  ['taper', { kind: 'taper', lo: 0, hi: 20, amount: 0.5, symmetric: false }],
  ['taper_sym', { kind: 'taper', lo: 0, hi: 20, amount: 2, symmetric: true }],
  ['bulge', { kind: 'bulge', lo: 5, hi: 15, amount: 1.8, symmetric: false }],
  ['stretch', { kind: 'stretch', lo: 0, hi: 12, amount: 1.5, symmetric: false }],
  ['stretch_sym', { kind: 'stretch', lo: -4, hi: 6, amount: 0.7, symmetric: true }],
  ['bend', { kind: 'bend', lo: 0, hi: 10, amount: 60, symmetric: false }],
  ['bend_sym', { kind: 'bend', lo: 2, hi: 14, amount: -90, symmetric: true }],
  ['bend_zero', { kind: 'bend', lo: 0, hi: 10, amount: 0, symmetric: false }],
].map(([k, o]) => {
  try { return [k, mapCase(o)]; } catch (e) { return [k, { error: e.message }]; }
});
out.mapErrors = [{ kind: 'twist', lo: 5, hi: 5, amount: 90 }, { kind: 'nope', lo: 0, hi: 5, amount: 1 }].map((o) => {
  try { return D.deformMap(o)(0, 0, 0); } catch (e) { return { error: e.message }; }
});
const flat = new Float64Array([1, 2, 3, -4, 5, 6, 7, 8, 9, 0, 0, 0, 10, -2, 3]);
out.points = [
  { kind: 'twist', axis: [0, 0, 1], origin: [1, 1, 1], lo: 0, hi: 8, amount: 120, symmetric: false, turn: 0 },
  { kind: 'taper', axis: [1, 0, 0], lo: -5, hi: 5, amount: 0.5, symmetric: true },
  { kind: 'bulge', axis: [0, 2, 0], origin: [0, 0, 0], lo: 0, hi: 6, amount: 2, symmetric: false },
  { kind: 'stretch', axis: [0, 0, 1], origin: [0, 0, 0], lo: -1, hi: 5, amount: 1.5, symmetric: true },
  { kind: 'bend', axis: [1, 0, 0], origin: [0, 0, 0], lo: 0, hi: 9, amount: 45, symmetric: false, turn: 20 },
  { kind: 'bend', axis: [0, 0, 1], origin: [0, 0, 0], lo: -2, hi: 6, amount: -30, symmetric: true, turn: -15 },
].map((o) => Array.from(D.deformPoints(flat, o), r9));
out.reach = [
  { axis: [1, 0, 0], origin: [0, 0, 0], lo: 0, hi: 9, amount: 45, symmetric: false, turn: 20 },
  { axis: [0, 0, 1], origin: [0, 0, 0], lo: -2, hi: 6, amount: -30, symmetric: true, turn: -15 },
  { axis: [0, 0, 1], origin: [1, 1, 1], lo: 0, hi: 8, amount: 90, symmetric: false, turn: 0 },
].map((o) => { const r = D.bendReach(flat, o); return { R: r9(r.R), reach: r9(r.reach) }; });
const boxMesh = {
  positions: new Float64Array([0, 0, 0, 4, 0, 0, 0, 4, 0, 4, 4, 0, 0, 0, 3, 4, 0, 3, 0, 4, 3, 4, 4, 3]),
  indices: new Uint32Array([0, 1, 2, 1, 3, 2, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4]),
};
out.refine = [
  D.refine(boxMesh, 2, { axis: [0, 0, 1], origin: [0, 0, 0], lo: 1, hi: 2.5, maxTris: 1000 }),
  D.refine(boxMesh, 1, { axis: [1, 0, 0], origin: [0, 0, 0], lo: 0.5, hi: 3.5, maxTris: 1000 }),
  D.refine(boxMesh, 10, { axis: [0, 0, 1], origin: [0, 0, 0], lo: 0, hi: 3, maxTris: 1000 }),
].map((r) => ({ positions: Array.from(r.positions, r9), indices: Array.from(r.indices), parent: Array.from(r.parent), passes: r.passes }));
out.refineTooMany = (() => { try { return D.refine(boxMesh, 0.5, { axis: [0, 0, 1], origin: [0, 0, 0], lo: 0, hi: 3, maxTris: 4 }); } catch (e) { return { error: e.message, tooMany: !!e.tooMany, tris: e.tris }; } })();
out.fineness = [
  [dd({}), 100], [dd({ kind: 'twist', amount: 360 }), 100], [dd({ kind: 'bend', amount: -180 }), 50], [dd({ kind: 'taper' }), 10],
  [dd({ kind: 'twist', amount: 6000 }), 10], [dd({ kind: 'bulge' }), 0.5],
].map(([f, sp]) => r9(D.autoFineness(f, sp)));
const fm = { positions: new Float64Array([0, 0, 0, 10, 0, 0, 0, 10, 0, 10, 10, 4]), indices: new Uint32Array([0, 1, 2, 1, 3, 2]) };
out.faceAxis = [
  D.faceAxisDir({ normal: [0, 0, 1], point: [1, 2, 3], tris: [0, 1] }, fm),
  D.faceAxisDir({ normal: [0, 3, 4], point: [1, 2, 3], tris: [] }, fm),
  D.faceAxisDir({ normal: [0, 0, 2], point: [0, 0, 0], tris: [0] }, { positions: fm.positions, indices: fm.indices }),
  D.faceAxisDir({ normal: [1, 0, 0], point: [5, 5, 5], tris: [1, 0] }, null),
  D.faceAxisDir({ normal: [0, 0, 0], point: [0.123456789, -0.987654321, 2.0000005], tris: [] }, null),
];

const base = { id: 'f2', type: 'deform', name: 'Deform1', kind: 'twist', dir: { kind: 'world', axis: 'z' }, lo: 0, hi: 50, amount: 90, symmetric: false, turn: 0, fineness: 0 };
out.dread = [
  base,
  { ...base, kind: 'bend', dir: { kind: 'line', sketch: 'f1', entity: 'l1' }, lo: -5, hi: 20, amount: -120, symmetric: true, turn: 30, fineness: 2.5 },
  { ...base, turn: null, fineness: null },
  { ...base, turn: 45, fineness: undefined },
  { ...base, dir: { kind: 'x' } }, { ...base, dir: null },
  { ...base, kind: 'x' }, { ...base, lo: 60, hi: 50 }, { ...base, lo: null }, { ...base, amount: 4000 }, { ...base, turn: 4000 },
  { ...base, fineness: 1e-4 }, { ...base, symmetric: 1 },
  { ...base, kind: 'taper', amount: 0.001 }, { ...base, kind: 'bulge', amount: 101 }, { ...base, kind: 'stretch', amount: 0.5 },
  { ...base, kind: 'taper', amount: 2, lo: 0, hi: 10 },
].map(readFeat);
out.ddeps = [
  D.deformDeps({ type: 'deform', dir: { kind: 'line', sketch: 'f1', entity: 'l1' } }),
  D.deformDeps({ type: 'deform', dir: { kind: 'axis', feature: 'f3' } }),
  D.deformDeps({ type: 'deform', dir: { kind: 'ref', feature: 'f4' } }),
  D.deformDeps({ type: 'deform', dir: { kind: 'world', axis: 'z' } }),
  D.deformDeps({ type: 'deform', dir: null }),
  D.deformDeps({ type: 'helix', dir: { kind: 'axis', feature: 'f3' } }),
].map((x) => x);
out.dpartDeps = P.dependsOn(readPart({ ...base, dir: { kind: 'line', sketch: 'f1', entity: 'l1' } }).features[1]);
out.duses = [D.usesDeform({ features: [base] }), D.usesDeform({ features: [kbase] }), D.usesDeform({ features: [] })];

for (const [k, v] of Object.entries(out)) {
  if (k === 'saw') console.log(k, fnv(JSON.stringify(v.map((x) => (x.error ? { error: x.error } : x)))));
  else console.log(k, fnv(JSON.stringify(v)));
}
