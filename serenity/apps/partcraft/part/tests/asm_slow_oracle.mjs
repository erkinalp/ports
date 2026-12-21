// The Node oracle for `asm_slow` (asm-slow.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `slow_report_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_slow_oracle.mjs /path/to/js-apps/partcraft/app/asm-slow.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-slow.js', import.meta.url));
const K = await import(pathToFileURL(jsArg).href);
const { trisOf, slowReport, pct, table, csv, TRIS_SHARE, COPIES_MANY, BUILD_SHARE, BUILD_MS, LOOSE_COPIES, LIGHT_TRIS, HEAVY_ROWS, DETAIL_TYPES } = K;

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const feat = (type, id) => ({ id: id || 'f1', type, name: type });
const part = (name, features) => ({ name, part: { name, features } });
const asm = {
  parts: {
    p1: part('Heavy Part', [feat('fillet', 'f1'), feat('sketch', 'f2')]),
    p2: part('a', [feat('import', 'f3')]),
    p3: part('No build', []),
    p4: part('A', [feat('thread', 'f4')]),
    p5: part('B', [feat('cpattern', 'f5'), feat('chamfer', 'f6')]),
    p6: part('B', []),
  },
  instances: [
    ...Array.from({ length: 12 }, (_, n) => ({ id: 'i' + (n + 1), part: 'p1' })),
    { id: 'i20', part: 'p2' }, { id: 'i21', part: 'p2' },
    ...Array.from({ length: 25 }, (_, n) => ({ id: 'i' + (n + 30), part: 'p4' })),
    { id: 'i100', part: 'p5' },
    ...Array.from({ length: 24 }, (_, n) => ({ id: 'i' + (n + 101), part: 'p5', pat: 'a1' })),
    ...Array.from({ length: 3 }, (_, n) => ({ id: 'i' + (n + 200), part: 'p6' })),
  ],
  patterns: [{ id: 'a1', source: 'i100', copies: Array.from({ length: 24 }, (_, n) => 'i' + (n + 101)) }],
};
const builds = new Map([
  ['p1', { ms: 250.04, stats: { tris: 120000 }, mesh: { indices: [] } }],
  ['p2', { ms: 10, mesh: { indices: Array(360).fill(0) } }],
  ['p4', { ms: 5, stats: { tris: 1000 } }],
  ['p5', { ms: 0.06, mesh: { indices: Array(30).fill(0) } }],
]);

const words = { head: ['Part', 'Features', 'Build ms', 'Tris each', 'Copies', 'Tris all', 'Share'], total: 'Total' };
const out = {};
const r1 = slowReport(asm, builds, { placeMs: 123.456, lightweight: false, problems: [{ free: true }, {}, { free: false, x: 1 }] });
out.report = r1;
out.table = table(r1, words);
out.csv = csv(r1, words);
out.table_dash = table(r1, { ...words, dash: '' });
out.report_light = slowReport(asm, builds, { placeMs: null, lightweight: true, problems: [] });
out.report_nobuild = slowReport(asm, new Map(), {});
out.report_empty = slowReport({}, new Map(), {});
out.tris = [trisOf(null), trisOf({}), trisOf({ stats: { tris: 0 } }), trisOf({ mesh: { indices: Array(359).fill(0) } }), trisOf({ stats: {}, mesh: { indices: Array(9).fill(0) } }), trisOf({ stats: { tris: '5' }, mesh: { indices: [1, 2, 3] } })];
out.pct = [pct(0.4321), pct(0.0004), pct(1), pct(0.05)];
out.consts = { TRIS_SHARE, COPIES_MANY, BUILD_SHARE, BUILD_MS, LOOSE_COPIES, LIGHT_TRIS, HEAVY_ROWS, DETAIL_TYPES };

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
