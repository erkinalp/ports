// The Node oracle for `sheet-limits.js`, `make-rules.js` and their part keys (`sheetCheck`, `makeRules`): prints the
// FNV-1a 64 hash of each case the Rust test `sheet_limits_and_make_rules_match_the_js_under_node` compares.
//   node tests/asm_part_sheet_rules_oracle.mjs /path/to/js-apps/partcraft/app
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
const S = await import(new URL('sheet-limits.js', appDir).href);
const MR = await import(new URL('make-rules.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.sheetConsts = { DEFAULT_ROWS: S.DEFAULT_ROWS, defaults: S.defaultLimits() };
const row = (extra) => ({ name: 'Mild', r: 1, f: 4, h: 2, ...extra });
const sc = (j) => S.cleanSheetCheck(j);
out.sheetClean = [
  null, {}, [], 'x', { rows: [row({})], use: 0 }, { rows: [row({}), row({ name: 'Al', r: 2.5, f: 8, h: 1.2 })], use: 1 },
  { rows: [row({ name: '  A\u0001B  ', r: 0.5, f: 0, h: 1000 })], use: 5 }, { rows: [row({ r: 0, f: 0, h: 0 })], use: -1 }, { rows: [row({ name: 'x'.repeat(80), r: 100, f: 1000, h: 1000 })], use: 1.5 },
  { rows: [row({ r: 0.1 }), row({ r: 100.1 }), null, 5, row({ f: 1001 }), row({ h: -1 }), row({ name: null }), { name: 5, r: 1, f: 1, h: 1 }] },
  { rows: [row({})], stock: { w: 1000, h: 500 } }, { rows: [row({})], stock: { w: 0.01, h: 1e6 } }, { rows: [row({})], stock: { w: 0.009, h: 500 } }, { rows: [row({})], stock: { w: 100, h: 1e6 + 1 } }, { rows: [row({})], stock: { w: 100 } },
  { rows: [row({})], stock: 'x' }, { rows: [], stock: { w: 10, h: 10 } },
  { rows: Array.from({ length: 45 }, (_, i) => row({ name: 'R' + i, r: i })) },
].map(sc);
out.sheetHelpers = (() => {
  const lim = { rows: [row({}), row({ name: 'B' })], use: 1, stock: null };
  return [S.limitsOf({ sheetCheck: lim }), S.limitsOf({}), S.limitsOf(null), S.rowOf(lim), S.rowOf({ rows: [row({})], use: 5 }), S.rowOf(S.defaultLimits())];
})();
out.rulesConsts = { DIRS: MR.DIRS, DIR_KEYS: MR.DIR_KEYS, MAX_SETS: MR.MAX_SETS, DEFAULT_SETS: MR.DEFAULT_SETS };
const cl = (kind, l) => MR.cleanLimits(kind, l);
out.limits = [
  cl('machining'), cl('machining', {}), cl('machining', { cutter: 25.5, reach: -1, wall: 'x', depthRatio: 0.05, dirs: ['+z', '-x', '+z', 'bad', 5] }),
  cl('machining', { cutter: 0, reach: 20000, wall: 2000, depthRatio: 0, dirs: 'fewest' }), cl('machining', { dirs: [] }), cl('machining', { dirs: 'plus' }), cl('machining', { dirs: null }),
  cl('machining', { cutter: null, reach: null, wall: null, depthRatio: null, dirs: ['+x', '-x', '+y', '-y', '+z', '-z'] }),
  cl('molding'), cl('molding', {}), cl('molding', { pull: '-y', draft: 60, wallMin: 5, wallMax: 2, radius: 'x' }),
  cl('molding', { pull: 'bad', draft: -3, wallMin: -1, wallMax: 20000, radius: 2000 }), cl('molding', { pull: null, draft: null, wallMin: 0, wallMax: 1e5 }),
  cl('other', { cutter: 3 }),
];
const set = (extra) => ({ name: 'A', kind: 'machining', ...extra });
out.sets = [
  MR.cleanSets(null), MR.cleanSets({}), MR.cleanSets([set({}), set({}), set({ name: ' A ' })]), MR.cleanSets([set({ name: 'B\u0001C  ', limits: { cutter: 0.5, dirs: ['+y', '+y', 'bad'] } })]),
  MR.cleanSets([set({ kind: 'bad' }), set({ name: '' }), null, 5, set({ kind: 'molding', name: 'M', limits: { pull: '-x', wallMin: 2, wallMax: 1 } }), set({ name: 'x'.repeat(90) })]),
  MR.cleanSets(Array.from({ length: 45 }, (_, i) => set({ name: 'S' + i }))),
].map((v) => v);
out.allSets = [
  MR.allSets({}), MR.allSets({ makeRules: [set({})] }), MR.allSets({ makeRules: [set({ name: 'Machining, general', limits: { cutter: 9 } }), set({ kind: 'molding', name: 'Mine' })] }),
  MR.setByName({ makeRules: [set({ name: 'Mine', kind: 'molding', limits: { pull: '-x' } })] }, 'molding', 'Mine'), MR.setByName({}, 'machining', 'Nope'), MR.setByName({}, 'machining', 'Machining, general'),
];
const R = (extra) => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [], ...extra });
out.partSheet = [null, {}, { rows: [row({})] }, { rows: [row({}), row({ name: 'Al' })], use: 1, stock: { w: 500, h: 300 } }, { rows: [] }, 'x'].map((sheetCheck) => R({ sheetCheck }));
out.partRules = [null, {}, [], [set({})], [set({ name: 'Mine', limits: { cutter: 0.25 } }), set({ kind: 'molding', name: 'M', limits: { pull: '-z' } })], [set({ kind: 'bad' })], 'x'].map((makeRules) => R({ makeRules }));
out.partAll = R({ codePart: { template: { name: 'T', target: { kind: 'standard', family: 'bolt' }, fields: [{ kind: 'text', text: 'M' }] }, code: 'M' }, expects: [{ kind: 'volume', op: '=', value: 100 }], sheetCheck: { rows: [row({})] }, makeRules: [set({})] });
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
