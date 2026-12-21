// The Node oracle for `stackup` analysis (stackup.js normalTail, analyze, fromPicks, directionsFor, projected,
// analyzeVector, fromPicks3, fromGdt, ISO2768, GDT_CHAR, generalTol): prints the FNV-1a 64 hash of each case the Rust
// test `stackup_analysis_matches_the_js_under_node` compares.
//   node tests/asm_stackup_analysis_oracle.mjs /path/to/js-apps/partcraft/app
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
const out = {};
out.consts = { GDT_CHAR: S.GDT_CHAR, ISO2768: S.ISO2768 };
out.normalTail = [0, 0.5, 1, 1.96, -1.5, 3, 10, -10].map(S.normalTail);
const lk = (id, extra) => ({ id, label: id.toUpperCase(), inst: 'i1', sign: 1, nominal: 1, up: 0.1, lo: -0.1, sens: 1, source: 'typed', ...extra });
out.analyze = [
  S.analyze({}),
  S.analyze({ links: [lk('l1', { nominal: 10, up: 0.1, lo: -0.2 }), lk('l2', { sign: -1, sens: 2, nominal: 5, up: 0.3, lo: -0.1 }), lk('l3', { nominal: 1, up: 0, lo: 0 })] }),
  S.analyze({ links: [lk('a', { nominal: 10, up: 0.2, lo: -0.1 }), lk('b', { nominal: 2, up: 0.1, lo: 0, sens: 0.5 }), lk('c', { sign: -1, nominal: 1, up: 0.05, lo: -0.05, sens: 2 })], spec: { min: 9, max: 12 } }),
  S.analyze({ links: [lk('a', { nominal: 5, up: 0.1, lo: -0.1 })], spec: { min: 6 } }),
  S.analyze({ links: [lk('a', { nominal: 5, up: 0.1, lo: -0.1 })], spec: { max: 3 } }),
  S.analyze({ links: [lk('a', { nominal: 0, up: 0, lo: 0 }), lk('b', { nominal: 0, up: 0, lo: 0 })], spec: { min: 0, max: 0 } }),
  S.analyze({ links: [lk('a', { nominal: -1, up: 0, lo: 0 })], spec: { min: 0 } }),
  S.analyze({ links: [lk('a', { nominal: 2, up: 0, lo: 0 })], spec: { max: 1 } }),
  S.analyze({ links: [lk('n1', { sens: undefined, up: 0.2, lo: 0, nominal: 3 }), lk('n2', { sens: 0.5, up: 0.2, lo: 0, nominal: 3 }), lk('n3', { sens: 0.5, up: 0.2, lo: 0, nominal: 3 }), lk('n4', { sens: 1, up: 0.2, lo: 0, nominal: 3 })], spec: { min: 0, max: 100 } }),
];
const p = (label, at, inst, extra) => ({ label, at, ...(inst !== undefined ? { inst } : {}), ...extra });
out.fromPicks = [
  S.fromPicks([p('A', [0, 0, 0], 'i1'), p('B', [5, 0, 0], 'i1'), p('C', [2, 0, 0], 'i2')], [1, 0, 0]),
  S.fromPicks([p('A', [0, 0, 0], 'i1'), p('B', [5, 0, 0], 'i1'), p('C', [2, 0, 0], 'i2')], [0, 2, 0], { part: (a, b) => 'P:' + a.label + '-' + b.label, iface: (a, b) => 'I:' + a.label + b.label }),
  S.fromPicks([p('A', [0, 0, 0]), p('B', [0, 0, 6])], [0, 0, 2], { part: () => 'same' }),
  S.fromPicks([p(5, [0, 0, 0], 'i1'), p(undefined, [1, 0, 0], 'i1')], [1, 0, 0]),
  S.fromPicks([p('A', [0, 0, 0], 'i1')], [1, 0, 0]),
];
out.directions = [
  S.directionsFor('x'), S.directionsFor('xy'), S.directionsFor('xyz'), S.directionsFor('xq'), S.directionsFor(90), S.directionsFor(-45),
  S.directionsFor(['x', 90, 'y'], { x: 'Along X', '90': 'Across' }), S.directionsFor('y', { y: '' }),
];
const vstack = {
  links: [
    { id: 'l1', label: 'A', inst: 'i1', sign: 1, nominal: 10, up: 0.1, lo: -0.1, sens: 2, source: 'typed', dir: [1, 0, 0] },
    { id: 'l2', label: 'B ρ', inst: 'i2', sign: -1, nominal: 5, up: 0, lo: 0, sens: undefined, source: 'measured', dir: [0, 1, 0], ang: { axis: [0, 0, 1], up: 5, lo: -3 } },
    { id: 'l3', label: 'C', sign: 1, nominal: 2, up: 0.2, lo: -0.2, sens: 0.5, source: 'typed', dir: [1, 1, 0], ang: { up: 2, lo: -1 } },
    { id: 'l4', label: 'D', sign: 1, nominal: 1, up: 0, lo: 0, sens: 1, source: 'typed', ang: { axis: [1, 0, 0], up: 0, lo: 0 } },
  ],
};
out.projected = [
  S.projected(vstack, [1, 0, 0]), S.projected(vstack, [0, 1, 0]), S.projected(vstack, [0, 0, 1]), S.projected({}, [1, 0, 0]),
  S.projected({ ...vstack, dir: [0, 0, 1], spec: { min: 1, max: 2 } }, [1, 0, 0]),
];
out.analyzeVector = [
  S.analyzeVector(vstack),
  S.analyzeVector({ links: [{ id: 'a', sign: 1, nominal: 3, up: 0.1, lo: -0.1, sens: 1, source: 'typed', dir: [3, 4, 0] }], outputs: [{ id: 'o1', name: 'X', dir: [1, 0, 0], spec: { min: 1, max: 5 } }, { id: 'gap', name: 'gap', dir: [0, 1, 0], spec: null }] }),
  S.analyzeVector({ links: [] }),
  S.analyzeVector({ links: [], outputs: [] }),
];
out.fromPicks3 = [
  S.fromPicks3([p('A', [0, 0, 0], 'i1'), p('B', [3, 4, 0], 'i1'), p('C', [3, 4, 12], 'i2')]),
  S.fromPicks3([p('A', [0, 0, 0], 'i1'), p('B', [1, 0, 0], 'i1')], { part: (a, b) => a.label + '/' + b.label }),
  S.fromPicks3([p('A', [2, 2, 2]), p('B', [2, 2, 2])], { part: () => 'zero' }),
  S.fromPicks3([p('A', [0, 0, 0])], {}),
];
out.gdt = [
  ...Object.keys(S.GDT_CHAR).map((ch) => S.fromGdt({ kind: 'fcf', char: ch, tol: 0.2, mod: 'none' })),
  S.fromGdt(null), S.fromGdt({}), S.fromGdt({ kind: 'fcf', char: 'position', tol: 0 }), S.fromGdt({ kind: 'fcf', char: 'position', tol: -1 }),
  S.fromGdt({ kind: 'fcf', char: 'position', tol: '0.2' }), S.fromGdt({ kind: 'fcf', char: 'bad', tol: 0.2 }), S.fromGdt({ kind: 'other', char: 'position', tol: 0.2 }),
  S.fromGdt({ kind: 'fcf', char: 'position', tol: 0.2, mod: 'M' }), S.fromGdt({ kind: 'fcf', char: 'flatness', tol: 0.1, mod: 'L' }),
  S.fromGdt({ kind: 'fcf', char: 'flatness', tol: 0.1, mod: 'X' }),
];
const tol = (t, n) => S.generalTol(t, n);
out.generalTol = [
  tol('ISO 2768-m', 10), tol('iso 2768–mK', 10), tol('2768-fH', 10), tol('2768-c', 10), tol('2768-v', 10), tol('2768-m', 1000),
  tol('2768-m', 0.4), tol('2768-m', 0.5), tol('2768-m', 3), tol('2768-m', 3.0001), tol('2768-m', 30), tol('2768-m', 30.0001),
  tol('2768-m', 120), tol('2768-m', 400), tol('2768-m', 2000), tol('2768-m', 4000), tol('2768-m', 4000.1),
  tol('2768-f', 2500), tol('2768-v', 3), tol('2768-v', 3.1), tol('2768-mK 2768-m', 10), tol('2768-m 2768-mK', 10),
  tol('±0.1', 10), tol('+/- 0.05', 10), tol('+-0.2', 10), tol('±0', 10), tol('±10001', 10), tol('x±0.1', 10),
  tol('±0,1', 10), tol('±−0.1', 10), tol('2768−m', 10), tol('+0.2/-0.1', 10), tol('+ 0.1 / - 0.05', 10), tol('+0.2/-0.1 x', 10),
  tol('+0.2', 10), tol('-0.1', 10), tol('+10001/-0.1', 10), tol('+0.1/-10001', 10), tol('', 10), tol(null, 10), tol(5, 10),
  tol('  2768-m  ', 10), tol('2768-m.', 10), tol('Some ± tolerance', 10),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
