// The Node oracle for cutter.js (0.13 MW.56): prints the FNV-1a 64 hash of each case the Rust test in `cutter.rs`
// compares.
//   node tests/asm_part_cutter_oracle.mjs /path/to/js-apps/partcraft/app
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
const C = await import(new URL('cutter.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const readPart = (feat) => { try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }); } catch (e) { return { error: e.message }; } };
const readFeat = (feat) => { const r = readPart(feat); return r.error ? r : r.features[1]; };
const clone = (x) => JSON.parse(JSON.stringify(x));

out.consts = {
  SIDES: C.CUTTER_SIDES, BASE: C.CUTTER_BASE, ICONS: C.CUTTER_ICONS, DEFAULTS: C.CUTTER_DEFAULTS.cutter(),
  LABEL: P.FEATURE_LABELS.cutter,
  FIELD_KEYS: ['height', 'edgeHeight', 'rimThick', 'wall', 'edge', 'rim'].map(C.fieldKey),
};
const sq = [[0, 0], [10, 0], [10, 10], [0, 10]];
const sq2 = [[2, 2], [4, 2], [4, 4], [2, 4]];
const sq3 = [[5, 5], [7, 5], [7, 7], [5, 7]];
const L = [[0, 0], [5, 0], [5, 5], [0, 5]];
out.inPoly = [
  [5, 5, sq], [20, 5, sq], [-1, 5, sq], [0, 5, sq], [10, 10, sq], [3, 3, sq2], [5, 5, L], [1, 1, L], [2, 2, sq2],
].map(([x, y, poly]) => C.inPoly([x, y], poly));
out.nest = [C.nestOf([sq, sq2, sq3]), C.nestOf([sq2, sq, sq3]), C.nestOf([sq]), C.nestOf([sq, sq3]), C.nestOf([sq, sq2]), C.nestOf([[0, 0], [2, 0], [2, 2], [0, 2], [1, 1], [2, 0]])];
out.nearest = [
  C.nearestOn([sq], [0, 5]), C.nearestOn([sq], [11, 12]), C.nearestOn([sq, sq2], [3, 3]), C.nearestOn([sq, sq2], [4.5, 3]),
  C.nearestOn([sq, sq2], [-5, 20]), C.nearestOn([L], [2.5, 2.5]), C.nearestOn([], [0, 0]), C.nearestOn([[[0, 0], [0, 0]]], [3, 4]),
].map((r) => (r === null ? null : { li: r.li, s: +r.s.toFixed(9), d: +r.d.toFixed(9) }));
out.clean = [
  {}, { bridges: null }, { bridges: { count: 2, width: 4, at: [[1, 2], [3, 4]] } }, { bridges: { count: 1.5, width: -2, at: [[1, 2], ['a', 1], [1, 2, 3], [5, 6]] } },
  { bridges: [] }, { bridges: { count: 0, width: 3, at: [] } }, { bridges: { count: 99, width: null, at: null } },
].map((f) => { const r = C.cleanCutter(clone(f)); return { bridges: r.bridges }; });
const cd = (extra) => ({ ...C.CUTTER_DEFAULTS.cutter(), ...extra });
out.problems = [
  cd({}), cd({ side: 'x' }), cd({ height: 0 }), cd({ wall: 0 }), cd({ edge: 0 }), cd({ rim: 0 }), cd({ rimThick: 0 }), cd({ edgeHeight: -1 }),
  cd({ edgeHeight: null }), cd({ bridges: null }), cd({ bridges: { count: 1.5, width: 3, at: [] } }), cd({ bridges: { count: 13, width: 3, at: [] } }),
  cd({ bridges: { count: 1, width: 0, at: [] } }), cd({ bridges: { count: 1, width: 3, at: null } }), cd({ edge: 2, wall: 1 }),
  cd({ edge: 1.2345678, wall: 1.2345678 }), cd({ edgeHeight: 20, height: 15 }), cd({ side: 'inside', edgeHeight: 15 }), cd({ side: 'centre', edge: 1.2 }),
  cd({ bridges: { count: 0, width: 0.5, at: [] } }), cd({ bridges: { count: 12, width: 0.5, at: [[1, 2]] } }),
].map((f) => C.cutterProblem(f));
out.facts = [
  [cd({}), 10], [cd({ side: 'inside' }), 10], [cd({ side: 'centre' }), 10], [cd({ edgeHeight: 0 }), 5],
  [cd({ height: 15, wall: 2, edge: 0.5, edgeHeight: 3, rim: 5, rimThick: 1, side: 'inside' }), 20.5],
  [cd({ height: 8, wall: 1.5, edge: 1.5, edgeHeight: 8, rim: 2, rimThick: 0.8, side: 'centre' }), 3],
  [cd({ height: 10, wall: 0.4, edge: 0.1, edgeHeight: 1, rim: 1, rimThick: 0.2, side: 'outside' }), 0.5],
].map(([f, r]) => { const x = C.cutterFacts(f, r); return { ring: +x.ring.toFixed(9), wall: +x.wall.toFixed(9), volume: +x.volume.toFixed(9) }; });
const cbase = { id: 'f2', type: 'cutter', name: 'Cutter1', sketch: 'f1', height: 15, wall: 1.2, edge: 0.4, edgeHeight: 2, rim: 4, rimThick: 1.5, side: 'outside', bridges: { count: 1, width: 3, at: [] } };
out.read = [
  cbase,
  { ...cbase, side: 'inside', bridges: { count: 2, width: 4, at: [[1, 2], [3, 4]] } },
  { ...cbase, side: 'centre', height: 20, wall: 2, edge: 0.5, edgeHeight: 3, rim: 5, rimThick: 1 },
  { ...cbase, bridges: { count: 0, width: 0.5, at: [] } },
  { ...cbase, sketch: 'f9' }, { ...cbase, sketch: null }, { ...cbase, sketch: undefined },
  { ...cbase, height: 0 }, { ...cbase, height: 1e5 + 1 }, { ...cbase, wall: 0.0000001 }, { ...cbase, edge: 0 }, { ...cbase, rim: 0 }, { ...cbase, rimThick: 0 },
  { ...cbase, edgeHeight: -1 }, { ...cbase, edgeHeight: 1e5 + 1 }, { ...cbase, edgeHeight: null },
  { ...cbase, side: 'bad' }, { ...cbase, side: null },
  { ...cbase, bridges: null }, { ...cbase, bridges: undefined }, { ...cbase, bridges: { count: 1.5, width: 3, at: [] } },
  { ...cbase, bridges: { count: 13, width: 3, at: [] } }, { ...cbase, bridges: { count: 1, width: 0, at: [] } },
  { ...cbase, bridges: { count: 1, width: 3, at: null } }, { ...cbase, bridges: { count: 1, width: 3, at: [[1, 2, 3]] } },
  { ...cbase, bridges: { count: 1, width: 3, at: [[1e9 + 1, 0]] } }, { ...cbase, bridges: { count: 1, width: 3, at: [['1', 0]] } },
  { ...cbase, bridges: { count: 1, width: 3, at: Array.from({ length: 201 }, () => [0, 0]) } },
  { ...cbase, edge: 2, wall: 1 }, { ...cbase, edgeHeight: 20, height: 15 },
].map(readFeat);
out.uses = [C.usesCutter({ features: [cbase] }), C.usesCutter({ features: [] })];
out.deps = P.dependsOn(readPart(cbase).features[1]);

for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
