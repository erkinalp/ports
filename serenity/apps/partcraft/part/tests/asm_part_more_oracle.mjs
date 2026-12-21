// The Node oracle for `codePart`, the feature `buildWhen` and `printFindings` in the part reader: prints the FNV-1a 64
// hash of each case the Rust test `part_code_build_when_findings_match_the_js_under_node` compares.
//   node tests/asm_part_more_oracle.mjs /path/to/js-apps/partcraft/app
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
const t1 = {
  name: 'T', target: { kind: 'standard', family: 'bolt' },
  fields: [
    { kind: 'text', text: 'M' },
    { kind: 'number', sets: 'd', min: 1, max: 20, scale: 0.1, decimals: 2, digits: 2 },
    { kind: 'text', text: ' ' },
    { kind: 'choice', sets: 'len', options: [{ code: 'L', value: 10 }, { code: 'LL', value: 20 }, { code: 's', value: 'short' }] },
    { kind: 'group', optional: true, fields: [{ kind: 'text', text: '-' }, { kind: 'number', sets: 'w', min: 0, max: 100, step: 0.5 }] },
  ],
};
const sketch = (id, extra) => ({ id, type: 'sketch', name: 'S' + id, plane: { kind: 'base', name: 'top' }, sketch: { entities: [], constraints: [] }, ...extra });
const base = (extra) => ({ format: 'partcraft', version: 2, name: 'P', features: [], ...extra });
const R = (extra) => P.readPart(base(extra));
const out = {};
out.codePart = [
  null, {}, [], { code: 'M10 LL' }, { template: t1, code: 'M10 LL' }, { template: t1, code: 'M10 LL', values: { d: 12.5, len: 'x'.repeat(30), w: 'bad' } },
  { template: t1, code: 'x'.repeat(201) }, { template: { name: 'bad' }, code: 'M10 LL' }, 'x',
].map((codePart) => R({ codePart }));
out.buildWhen = [
  sketch('f1'), sketch('f2', { buildWhen: 'x > 1' }), sketch('f3', { buildWhen: '  a\u0001b  ' }), sketch('f4', { buildWhen: 5 }),
  sketch('f5', { buildWhen: null }), sketch('f6', { buildWhen: '' }), sketch('f7', { buildWhen: 'y'.repeat(1200) }),
  sketch('f8', { buildWhen: 'ok', suppressed: true }),
].map((f, i) => P.readPart(base({ features: [f] })));
const island = { kind: 'island', z: 1.5, w: 2, d: 3, area: 6 };
const tip = { kind: 'tip', z: 2, ratio: 0.5, width: 1, tall: 4, reason: 'tall' };
const lift = { kind: 'lift', z: 0, length: 2, sharp: 0.1, share: 0.5 };
const weak = { kind: 'weak', z: 3, area: 1, ratio: 0.2 };
const bridge = { kind: 'bridge', z: 4, span: 8 };
const kept = (o) => R({ printFindings: o });
out.printFindings = [
  null, {}, [], 'x', { height: 0, items: [island] }, { height: 12.345, items: [] }, { height: 1e4, items: [island] }, { height: 1e4 + 1, items: [island] },
  { height: 5, items: [island, tip, lift, weak, bridge] },
  { height: 8, items: [island, { kind: 'bad', z: 1 }, { kind: 'island', z: -1, w: 1, d: 1, area: 1 }, { kind: 'island', z: 1, w: 1e12 + 1, d: 1, area: 1 }, { kind: 'tip', z: 1, ratio: 1, width: 1, tall: 1, reason: 'bad' }, { kind: 'tip', z: 1, ratio: 1, width: 1, tall: 1, reason: 'outside' }, null, 5, { kind: 'bridge', z: 1, span: '2' }, { kind: 'lift', z: 1, length: 1, sharp: 1, share: 1 }] },
  { height: 9, items: Array.from({ length: 105 }, (_, i) => ({ kind: 'island', z: i, w: 1, d: 1, area: 1 })) },
  { height: '5', items: [island] }, { height: 5, items: 'x' },
].map(kept);
out.all = P.readPart(base({
  features: [sketch('f2', { buildWhen: 'x > 1' })], codePart: { template: t1, code: 'M10 LL' },
  printFindings: { height: 2.5, items: [bridge, tip] }, nozzle: 0.4,
}));
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
