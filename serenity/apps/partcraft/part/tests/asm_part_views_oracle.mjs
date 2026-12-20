// The Node oracle for `savedViews` in the part reader (readViews + cleanViews with bodyFeatures / sketch ids): prints
// the FNV-1a 64 hash of each case the Rust test `part_saved_views_match_the_js_under_node` compares.
//   node tests/asm_part_views_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  '  catch (e) {',
  "    if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) {",
  "      return { url: 'data:text/javascript,export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true };",
  '    }',
  '    throw e;',
  '  }',
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const P = await import(new URL('part.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const feats = [
  { id: 'f2', type: 'sketch', name: 'S', plane: { kind: 'base', name: 'top' }, sketch: { entities: [], constraints: [] } },
  { id: 'f1', type: 'extrude', name: 'Base', sketch: 'f2', op: 'add', end: 'blind', depth: 10 },
  { id: 'f3', type: 'extrude', name: 'Second', sketch: 'f2', op: 'add', end: 'blind', depth: 5 },
];
const cam = (extra) => ({ eye: [10, 20, 30], target: [0, 0, 0], up: [0, 1, 0], half: 50, lens: 'perspective', ...extra });
const view = (extra) => ({ id: 'v1', name: 'Iso', cam: cam({}), hide: { bodies: ['f1', 'f9', 'x', 'f1.f9', 'f2', 'f12', 'f3.f2'], sketches: ['f1', 'f2', 'bad', 'f9'], planes: true }, ...extra });
const basePart = () => ({ format: 'partcraft', version: 2, name: 'P', features: JSON.parse(JSON.stringify(feats)) });
const R = (savedViews) => P.readPart({ ...basePart(), savedViews });
const out = {};
out.views = R([view({})]);
out.two = R([view({ id: 'v1', name: 'Iso' }), view({ id: 'v2', name: 'Front', cam: cam({ eye: [0, 0, 100], up: [0, 1, 0] }), hide: { bodies: [], sketches: [], planes: false } })]);
out.dupeName = R([view({ id: 'v1', name: 'Same' }), view({ id: 'v2', name: 'Same' })]);
out.hideAll = R([view({ hide: { bodies: ['x', 'y'], sketches: [], planes: true } })]);
out.list = [
  null, [], [view({ id: 'v1' }), view({ id: 'v1' })], [{ id: 'v1', name: 'Iso' }], [{ id: 'v2', name: 'Iso', cam: cam({}), hide: { bodies: [], sketches: [], planes: true } }],
  [view({ hide: { bodies: [], sketches: [], planes: 'yes' } })], [view({ cam: cam({ half: 0 }) })], [view({ cam: cam({ lens: 'ortho' }) })],
  [view({ name: '' })], 'x', {},
].map((sv) => R(sv));
out.combined = P.readPart({ ...basePart(), webPage: { mode: 'configs', picks: [{ name: 'a', min: 0, max: 1, steps: 2 }] }, paramSweep: { specs: [{ name: 'a' }] }, savedViews: [view({})], deleted: [{ id: 'd1', at: '2026-12-07', items: [{ f: { id: 'f9', type: 'extrude', name: 'Gone' }, after: null, index: 0 }] }], exportOnSave: { on: true, formats: ['step'], pattern: '{name}' } });
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
