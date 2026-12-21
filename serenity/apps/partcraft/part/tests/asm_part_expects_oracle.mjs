// The Node oracle for `expects` in the part reader (expect.js cleanExpects): prints the FNV-1a 64 hash of each case the
// Rust test `part_expects_match_the_js_under_node` compares.
//   node tests/asm_part_expects_oracle.mjs /path/to/js-apps/partcraft/app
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
const R = (expects) => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [], expects });
const out = {};
out.basic = [null, undefined, {}, 'x', [], [{ kind: 'volume', op: '=', value: 100 }]].map(R);
out.valid = R([
  { kind: 'volume', op: '=', value: 100 }, { kind: 'area', op: '<', value: 50.5 }, { kind: 'size x', op: '<=', value: 10 },
  { kind: 'size y', op: '>', value: 0 }, { kind: 'size z', op: '>=', value: -1 }, { kind: 'mass', op: '=', expr: 'density * volume', tol: 0.001 },
  { kind: 'bodies', op: 'between', value: 1, value2: 3, id: 'bodies_ok' }, { kind: 'wall', op: 'between', expr: 'x + 1', expr2: 'x * 2', tol: 5, note: 'hi' },
  { kind: 'mass', op: '=', value: 1, tol: 0, id: 'e1' }, { kind: 'mass', op: '=', value: 2, id: 'e1' }, { kind: 'wall', op: '=', value: 3 },
]);
out.dropped = R([
  { kind: 'bad', op: '=', value: 1 }, { kind: 'volume', op: '==', value: 1 }, { kind: 'volume', op: 'between', value: 1 },
  { kind: 'volume', op: 'between', value2: 2 }, { kind: 'volume', op: 'between', expr: 'x' }, { kind: 'volume', op: 'between', expr: 'x', expr2: 'y +' },
  { kind: 'volume', op: '=', value: '5' }, { kind: 'volume', op: '=', value: 1e12 + 1 }, { kind: 'volume', op: '=', value: 1e12 },
  { kind: 'volume', op: '=', value: 1, tol: -1 }, { kind: 'volume', op: '=', value: 1, tol: 'x' }, { kind: 'volume', op: '=', value: 1, tol: null, note: null },
  { kind: 'volume', op: '=', value: 1, id: 'bad id' }, { kind: 'volume', op: '=', value: 1, id: 'a'.repeat(25) }, { kind: 'volume', op: '=', value: 1, id: 'good_id-1' },
  { kind: 'volume', op: '=', value: 1, id: 'x'.repeat(24) }, null, 5, 'x', [],
]);
out.exprs = R([
  { kind: 'volume', op: '=', expr: 'x + 1' }, { kind: 'volume', op: '=', expr: '   ' , value: 4 }, { kind: 'volume', op: '=', expr: '1 +', value: 4 },
  { kind: 'volume', op: '=', expr: '  2 * 3  ' }, { kind: 'volume', op: '=', expr: 'y'.repeat(1000) }, { kind: 'volume', op: '=', expr: 'y'.repeat(1001) },
  { kind: 'volume', op: '=', expr: '  ' + 'y'.repeat(1000) + '  ' }, { kind: 'volume', op: '=', expr: 'x', value: 1 },
  { kind: 'volume', op: '=', expr: 5 }, { kind: 'volume', op: '=', value: 1, expr: '' }, { kind: 'volume', op: '=', value: 1, expr: null },
]);
out.notes = R([
  { kind: 'volume', op: '=', value: 1, note: '  a\u0001b  ' }, { kind: 'volume', op: '=', value: 1, note: 'n'.repeat(250) },
  { kind: 'volume', op: '=', value: 1, note: '' }, { kind: 'volume', op: '=', value: 1, note: 5 }, { kind: 'volume', op: '=', value: 1, note: 'x'.repeat(200) },
]);
out.many = R(Array.from({ length: 105 }, (_, i) => ({ kind: 'volume', op: '=', value: i })));
out.ids = R([
  { kind: 'volume', op: '=', value: 1, id: 'e2' }, { kind: 'volume', op: '=', value: 2 }, { kind: 'volume', op: '=', value: 3, id: 'e1' },
  { kind: 'volume', op: '=', value: 4 }, { kind: 'volume', op: '=', value: 5, id: 'e3' }, { kind: 'volume', op: '=', value: 6 },
  { kind: 'volume', op: '=', value: 7, id: 'f1' }, { kind: 'volume', op: '=', value: 8, id: 'f1' }, { kind: 'volume', op: '=', value: 9 },
]);
out.partial = R([{ kind: 'volume', op: '=', value: 1 }, { kind: 'bad', op: '=', value: 1 }, { kind: 'mass', op: 'between', expr: 'x', expr2: 'y' }]);
out.none = R([{ kind: 'bad', op: '=', value: 1 }]);
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
