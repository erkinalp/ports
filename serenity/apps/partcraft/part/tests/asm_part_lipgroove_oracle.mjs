// The Node oracle for lipgroove.js (0.14 MW.148): prints the FNV-1a 64 hash of each case the Rust test in
// `lipgroove.rs` compares.
//   node tests/asm_part_lipgroove_oracle.mjs /path/to/js-apps/partcraft/app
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
const L = await import(new URL('lipgroove.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const F = 'f1.face:top';
const readFeat = (feat) => { try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }).features[1]; } catch (e) { return { error: e.message }; } };
const readPart = (feat) => { try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }); } catch (e) { return { error: e.message }; } };

out.consts = {
  MODES: L.LIP_MODES, SIDES: L.LIP_SIDES, FITS: L.LIP_FITS, MAX_TAPER: L.MAX_TAPER, MIN_WALL_LEFT: L.MIN_WALL_LEFT,
  SIZE_KEYS: L.SIZE_KEYS, BASE: L.LIPGROOVE_BASE, ICONS: L.LIPGROOVE_ICONS, DEFAULTS: L.LIPGROOVE_DEFAULTS.lipgroove(),
  LABEL: P.FEATURE_LABELS.lipgroove,
};
const ld = (extra) => ({ ...L.LIPGROOVE_DEFAULTS.lipgroove(), ...extra });
out.problems = [
  ld({}), ld({ mode: 'x' }), ld({ side: 'x' }), ld({ width: 0 }), ld({ height: 0 }), ld({ width: 1e5 + 1 }), ld({ gap: -1 }), ld({ gap: 100.1 }),
  ld({ taper: -1 }), ld({ taper: 10.1 }), ld({ chamfer: -0.1 }), ld({ chamfer: 1.5, height: 1.5 }), ld({ chamfer: 2, height: 1.5 }),
  ld({ width: 0.5, height: 1.5, taper: 10, chamfer: 0.2 }), ld({ mode: 'groove', width: 0.5, height: 1.5, gap: 0.2, taper: 10 }),
  ld({ mode: 'groove', width: 1, height: 1, gap: 0.5, taper: 0 }), ld({ mode: 'groove', width: 2, side: 'middle', height: 2, gap: 0.2 }),
  ld({ mode: 'lip', width: 1.23456789, height: 1.23456789, chamfer: 1.23456789 }), ld({ mode: 'groove', width: 0.4, height: 0.1, gap: 0.1, taper: 5 }),
  ld({ side: 'outer', mode: 'groove', taper: 10, width: 1, height: 3, gap: 1 }),
].map((f) => L.lipgrooveProblem(f));
out.cutSizes = [ld({}), ld({ width: 2, height: 3, gap: 0.5 }), ld({ mode: 'groove', width: 1.2, height: 1.5, gap: 0.2 })].map((f) => L.cutSizes(f));
out.wall = [
  [ld({ side: 'inner', width: 1.2 }), 3], [ld({ side: 'outer', width: 1.2 }), 3], [ld({ side: 'middle', width: 1.2 }), 3],
  [ld({ side: 'inner', width: 1.2, mode: 'groove', gap: 0.2 }), 3], [ld({ side: 'inner', width: 0.4, mode: 'groove', gap: 0.2 }), 2],
  [ld({ side: 'outer', width: 0.4, mode: 'lip', gap: 0.5 }), 2], [ld({ side: 'middle', width: 0.4, mode: 'groove', gap: 0.2 }), 2],
].map(([f, w]) => L.wallBeside(f, { wall: w }));
out.sizes = [ld({}), ld({ side: 'outer', width: 2, height: 3, gap: 0.3, taper: 4, chamfer: 0.1 })].map((f) => L.sizesOf(f));
out.good = [
  null, {}, ld({}), ld({ side: 'x' }), ld({ width: 0 }), ld({ gap: -1 }), ld({ taper: 11 }), ld({ chamfer: -1 }), ld({ side: 'outer', width: 2, height: 3, gap: 0.3, taper: 4, chamfer: 0.1 }),
].map((s) => L.goodSizes(s));
const lbase = { id: 'f2', type: 'lipgroove', name: 'LipGroove1', faces: [{ name: F }] };
out.read = [
  lbase,
  { ...lbase, mode: 'groove', side: 'outer', width: 2, height: 3, gap: 0.3, taper: 4, chamfer: 0.1 },
  { ...lbase, side: 'middle', width: 0.5, height: 1, gap: 0, taper: 0, chamfer: 0 },
  { ...lbase, faces: [{ name: F, at: [1, 2, 3] }] },
  { ...lbase, faces: [{ name: F, at: [0, 0, 0] }] },
  { ...lbase, faces: [] }, { ...lbase, faces: [{ name: F }, { name: F }] }, { ...lbase, faces: [{ name: 'x' }] }, { ...lbase, faces: [null] }, { ...lbase, faces: [{ name: F, at: [1, 2] }] }, { ...lbase, faces: [{ name: F, at: null }] }, { ...lbase, faces: [{ name: F, at: [1e9 + 1, 0, 0] }] },
  { ...lbase, faces: 'x' }, { ...lbase, faces: [{ name: F, at: [1, 2, 3], extra: 1 }] },
  { ...lbase, mode: 'x' }, { ...lbase, side: 'x' }, { ...lbase, width: 0 }, { ...lbase, height: 0 }, { ...lbase, gap: -1 }, { ...lbase, taper: 11 }, { ...lbase, chamfer: -1 },
  { ...lbase, mode: 'x', width: 0 },
  { ...lbase, width: 0, side: 'x' },
].map(readFeat);
out.uses = [L.usesLipgroove({ features: [lbase] }), L.usesLipgroove({ features: [] })];
const lfull = { ...L.LIPGROOVE_DEFAULTS.lipgroove(), id: 'f2', type: 'lipgroove', name: 'LipGroove1', faces: [{ name: F }] };
out.deps = P.dependsOn(readPart(lfull).features[1]);

for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
