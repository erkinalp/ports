// The Node oracle for `asm_place::read_grids` (asm-place.js readGrids): prints the FNV-1a 64 hash of each case the Rust
// test `grids_match_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_grids_oracle.mjs /path/to/js-apps/partcraft/app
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
const AP = await import(new URL('asm-place.js', appDir).href);
const PART = await import(new URL('part.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const insts = new Set(['i1', 'i2']);
const run = (raw) => {
  const seen = new Set();
  const take = (id, re) => { if (typeof id !== 'string' || !re.test(id) || seen.has(id)) throw new Error('bad id'); seen.add(id); return id; };
  return AP.readGrids(raw, insts, PART.readPlane, take);
};
const base = (extra = {}) => ({ id: 'g1', name: 'Grid A', inst: 'i1', plane: { kind: 'base', name: 'top' }, o: [0, 0, 0], x: [1, 0, 0], y: [0, 0, 1], sx: 10, sy: 20, nx: 3, ny: 2, ...extra });
const out = {};
out.consts = { MAX_POSITIONS: AP.MAX_POSITIONS, MAX_GRIDS: AP.MAX_GRIDS };
out.empty = [run(null), run({}), run([])];
out.valid = run([
  base(),
  base({ id: 'g2', name: '', plane: { kind: 'face', feature: 'f1', face: 'start' }, o: [1.5, -2, 3], x: [0.7071067811865476, 0, -0.7071067811865476], y: [0, 1, 0], sx: 12.5, sy: 0.001, nx: 1, ny: 2000, read: true }),
  base({ id: 'g3', name: 'a\u0001b\u007fc', inst: 'i2', plane: { kind: 'base', name: 'front' }, read: false }),
  base({ id: 'g4', name: 'n'.repeat(100), plane: { kind: 'base', name: 'right' } }),
  base({ id: 'g6', plane: { kind: 'face', feature: 'f1234567890', face: 'start' } }),
]);
out.invalid = run([
  base({ id: 'g9', inst: 'i9' }),
  base({ id: 'x1' }),
  base({ id: 'g01' }),
  base({ id: 'g10', o: [1e10, 0, 0] }),
  base({ id: 'g11', x: [1.1, 0, 0] }),
  base({ id: 'g12', y: [0, 1.0000011, 0] }),
  base({ id: 'g13', sx: 0.0001 }),
  base({ id: 'g14', sy: 2e6 }),
  base({ id: 'g15', nx: 1.5 }),
  base({ id: 'g16', ny: 0 }),
  base({ id: 'g17', nx: 100, ny: 21 }),
  base({ id: 'g18', plane: { kind: 'bad' } }),
  base({ id: 'g19', plane: { kind: 'base', name: 'side' } }),
  base({ id: 'g1' }),
  'notobj',
  base({ id: 'g5', plane: { kind: 'face', feature: 'f12345678901234567', face: 'start' } }),
]);
out.dup = run([base(), base({ id: 'g1' })]);
out.bounds = run([
  base({ id: 'g20', x: [-1.000001, 0, 0], y: [0, 0, 1.000001], sx: 1e6, sy: 1e6, nx: 1, ny: 1, o: [-1e9, 1e9, 0] }),
]);
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
