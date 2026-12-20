// The Node oracle for `combView`, `mirrored`, `webPage`, `paramSweep`, `deleted` and `exportOnSave` in the part reader:
// prints the FNV-1a 64 hash of each case the Rust test `part_keep_keys_match_the_js_under_node` compares.
//   node tests/asm_part_keep_oracle.mjs /path/to/js-apps/partcraft/app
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
const base = { format: 'partcraft', version: 2, name: 'P', features: [] };
const raw = (extra) => ({ ...base, ...extra });
const R = (extra) => P.readPart(raw(extra));
const out = {};
out.combView = [null, {}, { len: 0.2, dens: 32 }, { len: 1, dens: 300 }, { len: -1, dens: 5 }, { len: 0.123456789, dens: 64.5 }, { len: '0.2', dens: null }, { len: 0.005, dens: 10.4 }, [], 'x', 0, { len: 0.5 }].map((combView) => R({ combView }));
out.mirrored = [true, false, 1, 'true', null].map((mirrored) => R({ mirrored }));
const pick = (extra) => ({ name: 'a', min: 0, max: 10, steps: 5, ...extra });
out.webPage = [
  null, {}, { mode: 'configs', configs: ['A', '', 'B', 5] }, { mode: 'sliders', picks: [pick({}), pick({ name: '' }), pick({ min: '0' }), pick({ max: 1e13 }), pick({ steps: 1 }), pick({ steps: 13 }), pick({ steps: 5.5 }), pick({ name: 'ba\u0001d' + 'x'.repeat(90), min: -5, max: 5, steps: 12 }), pick({ name: 'b' }), pick({ name: 'c' })] },
  { mode: 'other', picks: [pick({ name: 'ok' })] }, { configs: ['C'] }, { picks: [pick({ name: 'n' })], configs: ['D', 'E'] }, [], 'x', 5,
].map((webPage) => R({ webPage }));
out.sweep = [
  null, {}, { specs: [] },
  { specs: [{ name: 'a', mode: 'list', start: 1, end: 2, steps: 3, list: '1,2' }, { name: 'b' }, { name: '' }, 5, { name: 'c', mode: 'x', start: null, list: 'x'.repeat(3000) }, { name: 'd' + 'y'.repeat(50), mode: 'list', start: null, end: 'e'.repeat(50), steps: 1234567, list: 'l'.repeat(2010) }] },
  { specs: [{ name: 'a\u0001b' }] }, [], 'x',
].map((paramSweep) => R({ paramSweep }));
out.exportOnSave = [
  null, {}, [], 'x',
  { on: true, formats: ['stl', 'step', 'stl', 'bad'] },
  { on: true, formats: ['step'], pattern: '\\my/{name}-{sheet}\u0001' },
  { on: true, formats: ['pdf'], pattern: 'no placeholder' },
  { on: true, formats: ['stl'] },
  { on: false, formats: ['step'] },
  { on: 1, formats: ['step'] },
  { on: true, formats: [] },
  { on: true, formats: 'step' },
  { on: true, formats: ['3mf', 'dxf'], pattern: 'x'.repeat(130) + '{name}' },
].map((exportOnSave) => R({ exportOnSave }));
const item = (extra) => ({ f: { id: 'f1', type: 'extrude', name: 'E1', depth: 5, nested: { a: [1, 2] } }, after: 'f0', index: 5, ...extra });
out.deleted = [
  null, {}, 'x',
  [{ id: 'd1', at: '2026-12-07T10:00:00Z', items: [item({}), item({ f: { id: 'f2', type: 'sketch', name: 'S' }, after: 'bad', index: -1 }), item({ f: { id: 'f3', type: 'extrude', name: 'E3' }, after: null, index: 100000 }), item({ f: { id: 'f4', type: 'extrude', name: 'E4' }, after: 'f9', index: 1.5 })] }],
  [{ id: 'd2', at: '2026-12-07T10:00:00+02:00', items: [item({})] }, { id: 'd3', at: '2026-12-07', items: [item({})] }, { id: 'd4', at: '2026-12-07T10:00:00.5Z', items: [item({})] }],
  [{ id: 'd5', at: '2026-12-07T10:00:00.123Z', items: [item({})] }, { id: 'd5', at: '2026-12-07T10:00:00Z', items: [item({})] }],
  [{ id: 'bad', at: '2026-12-07T10:00:00Z', items: [item({})] }, { id: 'd6', at: 'not a date', items: [item({})] }, { id: 'd7', at: '2026-12-07T10:00:00Z', items: [] }, { id: 'd8', at: '2026-12-07T10:00:00Z', items: [item({ f: { id: 'x1', type: 'extrude', name: 'E' } })] }, { id: 'd9', at: '2026-12-07T10:00:00Z', items: [item({ f: { id: 'f5', type: 5, name: 'E' } })] }, { id: 'd10', at: '2026-12-07T10:00:00Z', items: [item({ f: [] })] }, { id: 'd11', at: '2026-12-07T10:00:00Z', items: [item({}), item({ f: { id: 'f6', type: 'extrude' } })] }, { id: 'd12', at: '2026-12-07T10:00:00Z', items: [item({ f: { id: 'f7', type: 'extrude', name: 'ok' } })] }, null, 5, { id: 'd13', at: '2026-12-07T10:00:00Z', items: [item({}), item({ f: { id: 'f8', type: 'extrude', name: 'ok2' } })] }],
  Array.from({ length: 52 }, (_, i) => ({ id: 'd' + (i + 1), at: '2026-12-07T10:00:00Z', items: [item({ f: { id: 'f' + (i + 1), type: 'extrude', name: 'N' + i } })] })),
].map((deleted) => R({ deleted }));
out.all = R({
  combView: { len: 0.25, dens: 100 }, mirrored: true, webPage: { mode: 'configs', picks: [pick({ name: 'p' })] }, paramSweep: { specs: [{ name: 'a' }] },
  deleted: [{ id: 'd1', at: '2026-12-07', items: [item({})] }], exportOnSave: { on: true, formats: ['step'], pattern: '{name}-{sheet}' }, nozzle: 0.4,
});
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
