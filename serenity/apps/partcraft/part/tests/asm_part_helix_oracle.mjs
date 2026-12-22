// The Node oracle for helix.js (0.13 MW.2: the Helix reference curve and the Coil feature, 0.14 MW.195 closed /
// ground ends): prints the FNV-1a 64 hash of each case the Rust test in `helix.rs` compares.
//   node tests/asm_part_helix_oracle.mjs /path/to/js-apps/partcraft/app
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
const H = await import(new URL('helix.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const readWith = (feats) => {
  try {
    const p = P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), ...feats] });
    return p.features.slice(1);
  } catch (e) { return { error: e.message }; }
};
const readFeat = (feat) => {
  const r = readWith([feat]);
  return Array.isArray(r) ? r[0] : r;
};

out.consts = {
  TYPES: [...H.HELIX_TYPES], HANDS: H.HELIX_HANDS, BY: H.HELIX_BY, BASE: H.HELIX_BASE, ICONS: H.HELIX_ICONS,
  LABELS: [P.FEATURE_LABELS.helix, P.FEATURE_LABELS.coil], DEFAULTS: [H.HELIX_DEFAULTS.helix(), H.HELIX_DEFAULTS.coil()],
  COIL_ENDS: H.COIL_ENDS, END_GAP: H.END_GAP, GROUND_DEPTH: H.GROUND_DEPTH, END_DEFAULTS: H.END_DEFAULTS,
};

out.coilEnds = [
  { profile: 'sketch', startEnd: 'closed' },
  {},
  { startEnd: 'closed' },
  { endEnd: 'ground' },
  { startEnd: 'open', endEnd: 'closed' },
  { startEnd: 'open', endEnd: 'closed', closedTurns: null, blendTurns: 2 },
  { startEnd: 'closed', endEnd: 'ground', closedTurns: 2, blendTurns: 1 },
  { startEnd: '', endEnd: 'closed' },
  { startEnd: 'closed', endEnd: 'closed', closedTurns: 1.5, blendTurns: 0.25 },
].map((f) => H.coilEnds(f));

const dims = (o) => H.helixDims({ radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, angle: 0, hand: 'right', taper: 0, ...o });
const pathJson = (p) => {
  if (!PathIsError(p)) {
    const rise = [0, 0.1, 0.25, 0.5, 1, 1.5, Math.max(0, p.turns - 0.5), p.turns].map((n) => +p.riseAt(n).toFixed(9));
    return { d: JSON.parse(JSON.stringify(p)), rise };
  }
  return p;
};
function PathIsError(p) { return p && typeof p === 'object' && 'error' in p; }
const pathCase = (d, ends, wire) => pathJson(H.coilPath(d, ends, wire));
const endsOf = (o) => ({ start: 'open', end: 'open', closed: 1, blend: 0.5, ...o });
out.coilPath = [
  pathCase(dims({}), endsOf({ start: 'closed' }), 2),
  pathCase(dims({ by: 'height', height: 30 }), endsOf({ start: 'closed', end: 'closed' }), 1),
  pathCase(dims({ hand: 'left' }), endsOf({ end: 'ground', closed: 1.5, blend: 1 }), 2),
  pathCase(dims({ pitch: 1 }), endsOf({ start: 'closed' }), 2),
  pathCase(dims({ turns: 1 }), endsOf({ start: 'closed', closed: 1, blend: 0.5 }), 2),
  pathCase(dims({ turns: 2 }), endsOf({ start: 'closed', closed: 0.5, blend: 2 }), 2),
  pathCase(dims({ by: 'height', height: 2 }), endsOf({ start: 'closed', end: 'closed', closed: 1, blend: 0.5 }), 2),
  pathCase(dims({ turns: 6 }), endsOf({}), 2),
  pathCase(dims({ turns: 8 }), endsOf({ start: 'ground' }), 2),
  pathCase(dims({ turns: 5.5 }), endsOf({ end: 'closed' }), 2),
];
const p1 = H.coilPath(dims({}), endsOf({ start: 'closed' }), 2);
const p2 = H.coilPath(dims({ hand: 'left' }), endsOf({ end: 'ground', closed: 1.5, blend: 1 }), 2);
out.coilLengths = [
  H.coilLengths(p1, 2),
  H.coilLengths({ ...p1, taper: 5 }, 2),
  H.coilLengths(p2, 2),
  H.coilLengths({ ...p2, ends: { start: 'ground', end: 'ground', closed: 1, blend: 0.5 } }, 1.5),
];

out.dims = [
  { radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, angle: 0, hand: 'right', taper: 0 },
  { radius: 12, pitch: 5, by: 'height', turns: 2, height: 20, angle: 30, hand: 'left', taper: 5 },
  { radius: 8, pitch: 2, by: 'turns', turns: 10, angle: -45, hand: 'left', taper: -3 },
  { radius: 10, pitch: 4, by: 'height', height: 12, turns: 99, hand: 'up' },
].map((h) => H.helixDims(h));

out.problem = [
  { radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24 },
  { radius: 10, pitch: 4, by: 'height', turns: 6, height: 24, taper: 80 },
  { radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, taper: -60 },
  { radius: 0, pitch: 4, by: 'turns', turns: 6, height: 24 },
  { radius: 10, pitch: 0, by: 'turns', turns: 6, height: 24 },
  { radius: 10, pitch: 4, by: 'turns', turns: -1, height: 24 },
  { radius: 10, pitch: 4, by: 'turns', turns: 6, taper: 89 },
  { radius: 10, pitch: 4, by: 'turns', turns: 6, taper: 90 },
  { radius: 10, pitch: 4, by: 'height', turns: 6, height: 0 },
  { radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, taper: 88 },
].map((h) => H.helixProblem(h));

const frameCases = [
  [[0, 0, 0], [0, 0, 1], 0],
  [[1, 2, 3], [1, 0, 0], 30],
  [[0, 0, 0], [0, 1, 0], 0],
  [[0, 0, 0], [0.3, 0.4, 0.5], -45],
  [[0, 0, 0], [0, 0, -1], 90],
  [[-2, 5, 1], [0.1, -0.2, 0.3], 15],
];
out.frame = frameCases.map(([o, d, a]) => H.helixFrame(o, d, a));
out.points = [
  [dims({}), frameCases[0], [0, 0.5, 1, 3, 24]],
  [dims({ taper: 5, hand: 'left' }), frameCases[1], [0, 2, 10, 20]],
  [dims({ taper: -3 }), frameCases[3], [0, 3, 9, 18]],
  [dims({ by: 'height', height: 12 }), frameCases[4], [0, 4, 8, 12]],
].flatMap(([d, [o, ax, a], us]) => us.map((u) => H.helixPoint(d, H.helixFrame(o, ax, a), u)));
out.polyline = [
  H.helixPolyline(dims({}), H.helixFrame([0, 0, 0], [0, 0, 1], 0), 8),
  H.helixPolyline(dims({ turns: 2 }), H.helixFrame([1, 1, 1], [0, 1, 0], 20), 48),
  H.helixPolyline(dims({ turns: 0.25 }), H.helixFrame([0, 0, 0], [0, 0, 1], 0), 4),
].map((pts) => pts.map((p) => p.map((x) => +x.toFixed(9))));
out.lengths = [
  dims({}),
  dims({ hand: 'left' }),
  dims({ taper: 5 }),
  dims({ taper: -3 }),
  dims({ by: 'height', height: 12, taper: 2 }),
].map((d) => +H.helixLength(d).toFixed(9));
out.riseLengths = [p1, p2, H.coilPath(dims({ taper: 5 }), endsOf({ end: 'closed' }), 2), H.coilPath(dims({ turns: 3 }), endsOf({ start: 'ground', end: 'ground', closed: 1, blend: 0.5 }), 1.5)]
  .map((p) => +H.helixLength(p).toFixed(9));
out.circle = [[10, 2, 6], [10, 1, 8], [0, 1, 3], [5, 2.5, 12]].map(([rho, r, m]) => H.circleLoop(rho, r, m).map(([x, y]) => [+x.toFixed(9), +y.toFixed(9)]));
out.volume = [
  [H.circleLoop(10, 1, 16), dims({})],
  [H.circleLoop(10, 1, 16), dims({ turns: 12 })],
  [[[8, 0], [12, 0], [12, 2], [8, 2]], dims({ turns: 6 })],
  [[[10, -1], [10, 1], [12, 1], [12, -1]], dims({ turns: 4, taper: 5 })],
  [[[0, 0], [1, 0], [1, 1]], dims({})],
].map(([loop, d]) => +H.coilVolume(loop, d).toFixed(9));

const hbase = { id: 'f2', type: 'helix', name: 'Helix1', radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, hand: 'right' };
const cbase = { id: 'f2', type: 'coil', name: 'Coil1', radius: 10, pitch: 4, by: 'turns', turns: 6, height: 24, hand: 'right', profile: 'circle', wire: 2, op: 'add' };
out.readHelix = [
  hbase,
  { ...hbase, angle: 30, hand: 'left', taper: 5, axis: { kind: 'world', axis: 'x' }, start: { kind: 'fixed', p: [1, 2, 3] } },
  { ...hbase, axis: null, start: null },
  { ...hbase, axis: { kind: 'line', sketch: 'f1', entity: 'l1' }, start: { kind: 'sketch', sketch: 'f1', entity: 'e1' } },
  { ...hbase, start: { kind: 'ref', feature: 'f1' } },
  { ...hbase, radius: 0 },
  { ...hbase, radius: 1e6 + 1 },
  { ...hbase, pitch: undefined },
  { ...hbase, by: 'x' },
  { ...hbase, turns: 0.0001 },
  { ...hbase, height: 1e8 },
  { ...hbase, angle: 4000 },
  { ...hbase, angle: null },
  { ...hbase, hand: 'up' },
  { ...hbase, taper: 90 },
  { ...hbase, taper: null },
  { ...hbase, axis: { kind: 'x' } },
  { ...hbase, axis: { kind: 'ref', feature: 'f1' } },
  { ...hbase, start: { kind: 'x' } },
].map(readFeat);
out.readCoil = [
  cbase,
  { ...cbase, profile: 'sketch', sketch: 'f1', wire: 1.5, op: 'cut' },
  { ...cbase, sketch: 'f9' },
  { ...cbase, profile: 'sketch' },
  { ...cbase, startEnd: 'closed', endEnd: 'ground', closedTurns: 1.5, blendTurns: 1, op: 'new' },
  { ...cbase, endEnd: 'closed', startEnd: 'closed' },
  { ...cbase, startEnd: 'closed', endEnd: 'closed', closedTurns: 1.5, blendTurns: 0.25, helix: 'f2' },
  { ...cbase, helix: 'f9' },
  { ...cbase, helix: 5 },
  { ...cbase, profile: 'star' },
  { ...cbase, wire: 0 },
  { ...cbase, op: 'join' },
  { ...cbase, op: undefined },
  { ...cbase, startEnd: 'bad' },
  { ...cbase, endEnd: null },
  { ...cbase, closedTurns: 4 },
  { ...cbase, blendTurns: 0.1 },
  { ...cbase, closedTurns: null },
  { ...cbase, blendTurns: null },
].map(readFeat);
const coilRef = { ...cbase, id: 'f3', name: 'Coil2', helix: 'f2' };
const coilBadRef = { ...cbase, id: 'f3', name: 'Coil2', helix: 'f2' };
out.readWith = [
  readWith([hbase, coilRef]),
  readWith([cbase, coilBadRef]),
];

const depCases = [
  { type: 'helix', axis: { kind: 'world', axis: 'z' }, start: null },
  { type: 'helix', axis: { kind: 'line', sketch: 'f1', entity: 'l1' }, start: { kind: 'sketch', sketch: 'f1', entity: 'e1' } },
  { type: 'helix', axis: { kind: 'axis', feature: 'f2' }, start: { kind: 'fixed', p: [0, 0, 0] } },
  { type: 'helix', axis: null, start: { kind: 'ref', feature: 'f2' } },
  { type: 'coil', helix: 'f2', axis: { kind: 'world', axis: 'z' }, start: null },
  { type: 'coil', helix: null, axis: { kind: 'line', sketch: 'f3', entity: 'l1' }, start: { kind: 'face', feature: 'f4', name: 'f4.face:top' } },
  { type: 'coil', helix: 'f2', axis: null, start: null },
  { type: 'dome', axis: { kind: 'line', sketch: 'f1', entity: 'l1' } },
  { type: 'helix', axis: { kind: 'line', sketch: 'f1' }, start: { kind: 'sketch', sketch: 'f1' } },
];
out.deps = depCases.map((f) => H.helixDeps(f, P.nameFeatures));
out.uses = [
  { features: [{ type: 'helix' }] },
  { features: [{ type: 'coil' }] },
  { features: [{ type: 'dome' }, { type: 'extrude' }] },
  { features: [] },
  { features: [{ type: 'coil', startEnd: 'closed' }] },
  { features: [{ type: 'coil', endEnd: 'ground', profile: 'circle' }] },
  { features: [{ type: 'coil', startEnd: 'open', endEnd: 'open' }] },
  { features: [{ type: 'helix', startEnd: 'closed' }] },
  { features: [{ type: 'coil', startEnd: 'closed', profile: 'sketch' }] },
].map((p) => [H.usesHelix(p), H.usesCoilEnds(p)]);

out.partDefaults = ['helix', 'coil'].map((ty) => {
  const p = P.addFeature(P.newPart('P'), ty, {});
  return { type: p.type, fields: Object.keys(p).filter((k) => k !== 'id' && k !== 'name') };
});

for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
