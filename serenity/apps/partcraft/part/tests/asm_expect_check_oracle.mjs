// The Node oracle for the expect.js checking half (shown, describe, checkExpects, failed, sideFromText): prints the
// FNV-1a 64 hash of each case the Rust test `expect_checking_matches_the_js_under_node` compares.
//   node tests/asm_expect_check_oracle.mjs /path/to/js-apps/partcraft/app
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
const E = await import(new URL('expect.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.shown = [100, 99.99999999, 99.9999999, 123.456789123, 0, -0, 1000000000000.5, 0.000123456789, 1e-12, 123456789012345, -99.99999999, 3.141592653589793].map((v) => E.shown(v));
const exps = E.cleanExpects([
  { kind: 'volume', op: '=', value: 120 },
  { kind: 'size x', op: '<', expr: 'x + 1' },
  { kind: 'mass', op: '=', expr: 'x', tol: 0.5 },
  { kind: 'wall', op: 'between', expr: 'x', value2: 20 },
  { kind: 'bodies', op: 'between', value: 1, value2: 3 },
  { kind: 'area', op: '=', expr: 'bad +' },
  { kind: 'volume', op: '>=', value: 0.001 },
  { kind: 'size y', op: '=', value: 2, tol: 0 },
]).list;
const vars = new Map([['x', 10], ['y', 2.5]]);
out.describe = [exps.map((e) => E.describe(e)), exps.map((e) => E.describe(e, vars)), exps.map((e) => E.describe(e, new Map()))];
const values = { volume: 120, area: 50, 'size x': 10, 'size y': 5, 'size z': 0, mass: null, bodies: 2, wall: 1.2 };
out.check = [
  E.checkExpects(exps, values, vars), E.checkExpects(exps, values, { x: 10, y: 2.5 }), E.checkExpects(exps, values, null),
  E.checkExpects(exps, { volume: 119.999999, area: NaN, 'size x': 11.0000000001, 'size y': 5, 'size z': 0, bodies: 2, wall: 1.2 }, vars),
  E.checkExpects(exps, {}, vars), E.checkExpects(null, values, vars), E.checkExpects([], values),
];
const more = E.cleanExpects([
  { kind: 'volume', op: '<', value: 120 }, { kind: 'volume', op: '<=', value: 120.0000000001 }, { kind: 'volume', op: '>', value: 119.999 },
  { kind: 'volume', op: '>=', value: 120.0000000001 }, { kind: 'volume', op: '=', value: 120.000001 }, { kind: 'volume', op: '=', value: 120.001 },
  { kind: 'volume', op: '=', value: 120.000001, tol: 0 }, { kind: 'bodies', op: 'between', value: 3, value2: 1 }, { kind: 'bodies', op: 'between', expr: 'x', expr2: 'x - 1' },
  { kind: 'volume', op: '=', value: 120, note: 'n' }, { kind: 'size x', op: '<', expr: 'nope + 1' },
]).list;
out.checkMore = [
  E.checkExpects(more, { volume: 120, bodies: 2, 'size x': 10 }, vars), E.checkExpects(more, { volume: 119, bodies: 2, 'size x': 10 }, vars),
  E.checkExpects(more, { volume: 120, bodies: 2, 'size x': 10 }, null),
];
out.failed = E.failed(E.checkExpects(more, { volume: 119, bodies: 2, 'size x': 10 }, vars));
out.sideFromText = [
  E.sideFromText(''), E.sideFromText('   '), E.sideFromText('5'), E.sideFromText('1e3'), E.sideFromText('1e13'), E.sideFromText('x + 1'),
  E.sideFromText('1 +'), E.sideFromText('10 mm'), E.sideFromText(5), E.sideFromText(null), E.sideFromText('abc'), E.sideFromText('-2.5'),
  E.sideFromText('x + y', ['x', 'y']), E.sideFromText('x + z', ['x', 'y']), E.sideFromText('1e12'), E.sideFromText('-1e13'), E.sideFromText('2 * 3'),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
