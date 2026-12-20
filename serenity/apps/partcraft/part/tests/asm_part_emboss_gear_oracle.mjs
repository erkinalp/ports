// The Node oracle for emboss.js and gear.js (0.13/0.14 features): prints the FNV-1a 64 hash of each case the Rust test
// `emboss_and_gear_readers_match_the_js_under_node` compares.
//   node tests/asm_part_emboss_gear_oracle.mjs /path/to/js-apps/partcraft/app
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
const E = await import(new URL('emboss.js', appDir).href);
const G = await import(new URL('gear.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const F = 'f1.face:top';
const readFeat = (feat) => { try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }).features[1]; } catch (e) { return { error: e.message }; } };

out.embossConsts = {
  MODES: E.EMBOSS_MODES, METHODS: E.EMBOSS_METHODS, WAYS: E.EMBOSS_WAYS, BASE: E.EMBOSS_BASE, DEFAULTS: E.EMBOSS_DEFAULTS.emboss(), LABEL: P.FEATURE_LABELS.emboss,
};
const ebase = (extra) => ({ id: 'f2', type: 'emboss', name: 'Emboss1', sketch: 'f1', faces: [{ name: F }], mode: 'raised', depth: 1, method: 'project', ...extra });
out.embossProblems = [
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1 }),
  E.embossProblem({ mode: 'flush', method: 'wrap', depth: 0.5, fillColor: '#D93025', way: 'ring', mirrored: true, chain: false, angle: 30, shift: 2 }),
  E.embossProblem({ mode: 'flush', method: 'wrap', depth: 0.5, fillColor: 'red' }),
  E.embossProblem({ mode: 'bad', method: 'project', depth: 1 }),
  E.embossProblem({ mode: 'raised', method: 'bad', depth: 1 }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1, way: 'spiral' }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1, way: null }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1, mirrored: 1 }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1, chain: 'no' }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 0.0001 }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 0 }),
  E.embossProblem({ mode: 'raised', method: 'project', depth: 1001 }),
  E.embossProblem({ mode: 'raised', method: 'wrap', depth: 1, angle: 3601 }),
  E.embossProblem({ mode: 'raised', method: 'wrap', depth: 1, angle: null }),
  E.embossProblem({ mode: 'raised', method: 'wrap', depth: 1, shift: -100001 }),
  E.embossProblem({ mode: 'raised', method: 'wrap', depth: 1, shift: null }),
];
out.embossRead = [
  ebase({}),
  ebase({ faces: [{ name: F, at: [1, 2, 3] }], mode: 'cut', depth: 2, method: 'wrap', angle: 45, shift: 1.5, centre: false, mirrored: true, way: 'ring', chain: true }),
  ebase({ mode: 'flush', fillColor: '#D93025', depth: 0.5 }),
  ebase({ centre: 0 }),
  ebase({ centre: null }),
  ebase({ faces: [null] }),
  ebase({ faces: [{ name: 'x' }] }),
  ebase({ faces: [{ name: 'f9.face:top' }] }),
  ebase({ faces: [{ name: F, at: [1, 2] }] }),
  ebase({ faces: [{ name: F, at: [1e9 + 1, 0, 0] }] }),
  ebase({ faces: 'x' }),
  ebase({ mode: 'bad' }),
  ebase({ depth: 0 }),
  ebase({ method: 'bad' }),
  ebase({ fillColor: 'bad' }),
  ebase({ way: 'bad' }),
  ebase({ mirrored: 'yes' }),
  ebase({ chain: 1 }),
  ebase({ angle: 4000 }),
  ebase({ shift: 2e5 }),
  ebase({ sketch: 'f9' }),
  ebase({ sketch: null }),
].map(readFeat);
out.embossRefAxes = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0.5, 0.5, 0.7071067811865476], [0, 0, -1]].map((d) => E.refAxes(d));
const cyl = { type: 'cylinder', axis: { o: [1, 2, 3], d: [0, 0, 1] }, r: 10 };
const cone = { type: 'cone', axis: { o: [0, 0, 0], d: [0, 0, 1] }, k: 0.5 };
const evalMap = (m, pts, mode) => pts.map(([u, v, t]) => mode === 'at' ? m.at(u, v, t) : mode === 'normal' ? m.normal(u, v) : m.angleOf(u, v));
const PTS = [[0, 0, 0], [5, 2, 0], [-3, 4, 1.5], [12, -5, -2]];
out.embossWrap = [0, 1].map((flip) => {
  const c = E.wrapMap(cyl, 1, 0.5, 2, !!flip), k = E.wrapMap(cone, -1, 0.25, 4, !!flip);
  return {
    cyl: { at: evalMap(c, PTS, 'at'), normal: evalMap(c, PTS, 'normal'), angle: [0, 5, -3, 12].map((u) => c.angleOf(u)) },
    cone: { at: evalMap(k, PTS, 'at'), normal: evalMap(k, PTS, 'normal'), angle: PTS.map(([u, v]) => k.angleOf(u, v)) },
  };
});
out.embossMisc = {
  upFlip: [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, -1, 0], [0, 0, 0]].map((d) => E.upFlip(d)),
  placeOf: [E.placeOf(cyl, [11, 2, 3]), E.placeOf(cyl, [1, 12, 8]), E.placeOf(cone, [2, 0, 4]), E.placeOf(cyl, [1, 2, 3])],
  angleGap: [[], [1], [0.1, 2, 4], [6.2, 0.1, 3], [5.5, 0.1, 0.2, 5.4], [0, Math.PI]].map((a) => E.angleGap(a)),
};
out.embossInlays = (() => {
  const part = { features: [
    { id: 'f2', type: 'emboss', name: 'E', mode: 'flush', fillColor: '#AABBCC' }, { id: 'f3', type: 'emboss', mode: 'raised' },
    { id: 'f4', type: 'emboss', name: 'F', mode: 'flush', fillColor: 'bad' }, { id: 'f5', type: 'emboss', mode: 'flush', fillColor: '#112233', suppressed: true },
    { id: 'f6', type: 'emboss', mode: 'flush', fillColor: '#112233' },
  ] };
  const regen = { results: new Map([
    ['f2', { status: 'ok', info: { inlays: [{ positions: [1, 2, 3], indices: [0, 1, 2], volume: 5 }] } }],
    ['f3', { status: 'ok', info: { inlays: [{ positions: [], indices: [], volume: 1 }] } }],
    ['f4', { status: 'ok', info: { inlays: [{ positions: [4], indices: [0], volume: 2 }, { positions: [5], indices: [1], volume: 3 }] } }],
    ['f6', { status: 'failed', info: { inlays: [] } }],
  ]) };
  return E.inlaysOf(part, regen);
})();
out.embossUses = [E.usesEmboss({ features: [{ type: 'emboss' }] }), E.usesEmboss({ features: [] })];

out.gearConsts = {
  KINDS: G.GEAR_KINDS, OPS: G.GEAR_OPS, HANDS: G.GEAR_HANDS, FORM_KINDS: G.FORM_KINDS, PAIR_KINDS: G.PAIR_KINDS, BORE_SHAPES: G.BORE_SHAPES,
  BASE: G.GEAR_BASE, ICONS: G.GEAR_ICONS, USUAL_SHAFTS: G.USUAL_SHAFTS, LABEL: P.FEATURE_LABELS.gear,
  DEFAULTS: G.GEAR_KINDS.map((k) => G.GEAR_DEFAULTS.gear(k)),
  FIELDS: G.GEAR_KINDS.map((k) => G.gearFields(k)),
};
out.gearShown = [
  { kind: 'spur' }, { kind: 'spur', bore: 0 }, { kind: 'spur', bore: 8, boreShape: 'd' }, { kind: 'spur', bore: 8, boreShape: 'round' },
  { kind: 'helical', form: 'cycloidal' }, { kind: 'rack', form: 'involute', bore: 8, boreShape: 'dd' }, { kind: 'wheel', bore: 8, boreShape: 'dd' }, { kind: 'bad', bore: 8, boreShape: 'd' },
].map((f) => G.gearFieldsShown(f));
const gbase = (extra) => ({ id: 'f2', type: 'gear', name: 'Gear1', kind: 'spur', plane: { kind: 'base', name: 'top' }, at: [0, 0], angle: 0, op: 'add', module: 2, teeth: 20, pressure: 20, width: 10, bore: 8, backlash: 0, helix: 15, hand: 'right', rim: 5, mate: 0, ...extra });
out.gearRead = [
  gbase({}),
  gbase({ kind: 'ring', teeth: 60, bore: 0, rim: 5 }),
  gbase({ kind: 'rack', teeth: 10, bore: 0, rim: 6, form: 'cycloidal', roll: 12 }),
  gbase({ kind: 'face', teeth: 24, outer: 40, inner: 20, tooth: 60, crest: 1, rootflat: 2, base: 4, clearance: 0.2, mating: true, bore: 6 }),
  gbase({ kind: 'bevel', mate: 40, shaft: 90, pair: true }),
  gbase({ kind: 'crown', mate: 12, base: 4 }),
  gbase({ kind: 'worm', mate: 30, starts: 2, wormDia: 20 }),
  gbase({ kind: 'wheel', mate: 30, starts: 1, wormDia: 20, throat: 3, boreShape: 'dd', flat: 6, boreClear: 0.1 }),
  gbase({ kind: 'helical', helix: 20, hand: 'left', form: 'involute', roll: 0, pair: false, plane: { kind: 'face', feature: 'f1', face: 'start' } }),
  gbase({ at: [10, 20], angle: 45, op: 'cut', reverse: true, boreShape: 'd', flat: 5, boreClear: 0.2, outer: 30, margin: 1 }),
  gbase({ kind: 'bad' }),
  gbase({ op: 'bad' }),
  gbase({ at: [0] }),
  gbase({ at: [0, 1e9 + 1] }),
  gbase({ angle: 4000 }),
  gbase({ plane: { kind: 'base', name: 'bad' } }),
  gbase({ plane: { kind: 'ref', feature: 'f9' } }),
  gbase({ module: 0 }),
  gbase({ teeth: 2 }),
  gbase({ teeth: 20.5 }),
  gbase({ pressure: 4 }),
  gbase({ width: 0 }),
  gbase({ bore: -1 }),
  gbase({ backlash: 501 }),
  gbase({ rim: 0 }),
  gbase({ boreShape: 'star' }),
  gbase({ flat: 0 }),
  gbase({ boreClear: 6 }),
  gbase({ helix: 0.1 }),
  gbase({ hand: 'up' }),
  gbase({ kind: 'face', teeth: 5 }),
  gbase({ kind: 'face', teeth: 24, outer: 0 }),
  gbase({ kind: 'face', teeth: 24, mating: 'yes' }),
  gbase({ form: 'other' }),
  gbase({ roll: -1 }),
  gbase({ shaft: 10 }),
  gbase({ starts: 5 }),
  gbase({ starts: 1.5 }),
  gbase({ wormDia: 0 }),
  gbase({ throat: -1 }),
  gbase({ pair: 'yes' }),
  gbase({ mate: 2001 }),
  gbase({ outer: -1 }),
  gbase({ form: null }),
  gbase({ shaft: null }),
  gbase({ pair: null }),
  gbase({ mate: null }),
  gbase({ roll: null }),
  gbase({ kind: 'worm', starts: 3, wormDia: 15.5 }),
  gbase({ kind: 'spur', bore: 0, boreShape: 'd' }),
  gbase({ kind: 'rack', rim: 1e-2, bore: 5 }),
  gbase({ kind: 'spur', bore: undefined, backlash: undefined, rim: undefined, helix: undefined, hand: undefined, mate: undefined }),
  gbase({ kind: 'spur', outer: 1e6, inner: 1e6, tooth: 40, crest: -1, rootflat: 1e6 }),
].map(readFeat);
out.gearDeps = [
  G.gearDeps({ type: 'gear', plane: { kind: 'base', name: 'top' } }, P.nameFeatures),
  G.gearDeps({ type: 'gear', plane: { kind: 'face', feature: 'f1', face: 'start', name: F } }, P.nameFeatures),
  G.gearDeps({ type: 'gear', plane: null }, P.nameFeatures), G.gearDeps({ type: 'dome', plane: { kind: 'face', feature: 'f1' } }, P.nameFeatures),
];
out.gearUses = [
  G.usesGear({ features: [{ type: 'gear' }] }), G.usesGear({ features: [] }),
  G.usesGearBore({ features: [{ type: 'gear', bore: 8, boreShape: 'd' }] }), G.usesGearBore({ features: [{ type: 'gear', bore: 0, boreShape: 'd' }] }),
  G.usesGearBore({ features: [{ type: 'gear', bore: 8, boreShape: 'round' }] }),
  G.usesGearMore({ features: [{ type: 'gear', kind: 'bevel' }] }), G.usesGearMore({ features: [{ type: 'gear', kind: 'spur', form: 'cycloidal' }] }),
  G.usesGearMore({ features: [{ type: 'gear', kind: 'spur', pair: true }] }), G.usesGearMore({ features: [{ type: 'gear', kind: 'spur' }] }),
];
for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
