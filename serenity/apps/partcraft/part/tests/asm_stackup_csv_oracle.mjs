// The Node oracle for `stackup::csv` / `csv_vector` (stackup.js csv, csvVector, with util.js csvCell and the stack.csv.*
// catalogs): prints the FNV-1a 64 hash of each CSV text the Rust test `stackup_csv_matches_the_js_under_node` compares.
//   node tests/asm_stackup_csv_oracle.mjs /path/to/js-apps/partcraft/app
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const S = await import(new URL('stackup.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const lk = (id, extra) => ({ id, label: id.toUpperCase(), inst: 'i1', sign: 1, nominal: 1, up: 0.1, lo: -0.1, sens: 1, source: 'typed', ...extra });
const stack = {
  links: [
    lk('l1', { nominal: 10.123456, up: 0.1, lo: -0.2, sign: 1, sens: 1, source: 'measured', inst: 'i1' }),
    lk('l2', { label: 'A, "B"', inst: 'i2', sign: -1, sens: 2, nominal: 5.5, up: 0.3, lo: -0.1, source: 'gdt' }),
    lk('l3', { label: '=sum(A1)', inst: undefined, sign: 1, nominal: 0, up: 0, lo: 0, sens: 0.5, source: 'general' }),
    lk('l4', { label: 'line\nbreak', sign: 1, nominal: -1, up: 0.00005, lo: -0.00004, sens: undefined, source: 'unknown' }),
    lk('l5', { label: '-dash', inst: null, sign: 1, nominal: 2, up: 0.1, lo: -0.1, sens: 1, source: undefined }),
  ],
  spec: { min: 0, max: 100 },
};
const res = S.analyze(stack);
const out = {};
out.csv = S.csv(stack, res);
out.csvCustom = S.csv(stack, res, (id) => (id ? '[' + id + ']' : '—'));
const vstack = {
  links: [
    { id: 'v1', label: 'A, x', inst: 'i1', sign: 1, nominal: 10, up: 0.1, lo: -0.1, sens: 1, source: 'typed', dir: [3, 4, 0], ang: { axis: [0, 0, 1], up: 5, lo: -3 } },
    { id: 'v2', label: '=B', inst: 'i2', sign: -1, nominal: 5, up: 0.2, lo: -0.2, sens: 1, source: 'measured', dir: [0, 1, 0] },
    { id: 'v3', label: 'C', sign: 1, nominal: 2, up: 0, lo: 0, sens: 1, source: 'gdt', dir: null },
  ],
  outputs: [{ id: 'o1', name: 'X, out', dir: [1, 0, 0], spec: { min: 1, max: 20 } }, { id: 'o2', name: 'Y', dir: [0, 1, 0], spec: null }],
};
const vres = S.analyzeVector(vstack);
out.vector = S.csvVector(vstack, vres);
out.vectorCustom = S.csvVector(vstack, vres, (id) => (id ? 'P:' + id : ''));
const vstackGap = { links: [{ id: 'a', sign: 1, nominal: 3, up: 0.1, lo: -0.1, sens: 1, source: 'typed', dir: [3, 4, 0] }] };
out.vectorGap = S.csvVector(vstackGap, S.analyzeVector(vstackGap));
out.csvEmpty = S.csv({ links: [] }, S.analyze({ links: [] }));
for (const [k, v] of Object.entries(out)) console.log(k, hash(v));
