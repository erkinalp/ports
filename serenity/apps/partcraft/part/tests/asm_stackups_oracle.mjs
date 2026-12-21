// The Node oracle for `stackup` (stackup.js readStackups / unit / isVector / LIMITS / SOURCES): prints the FNV-1a 64
// hash of each case the Rust test `stackups_match_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_stackups_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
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
out.consts = { LIMITS: S.LIMITS, SOURCES: S.SOURCES };
out.unit = [S.unit([1, 2, 2]), S.unit([0, 0, 0]), S.unit([1e-13, 0, 0]), S.unit([-3, 0, 4])];
out.isVector = [
  S.isVector({ outputs: [{}] }), S.isVector({ links: [{ dir: [1, 0, 0] }] }), S.isVector({}), S.isVector({ outputs: [] }),
  S.isVector({ links: [{}] }), S.isVector({ outputs: [], links: [{ dir: null }] }),
];
const inst = ['i1', 'i2'];
const link1 = { id: 'l1', label: 'A\u0001B', inst: 'i2', sign: -1, nominal: 10, up: 0.1, lo: -0.1, sens: 2, source: 'gdt', ref: 'D1' };
const link2 = { id: 'bad', label: 'x'.repeat(100), inst: 'i9', sign: 1, nominal: 0, up: 0, lo: 0, sens: 0, source: 'other', dir: [3, 0, 4] };
const link3 = { id: 'l3', nominal: 5, up: 1, lo: -2, sens: -2, ang: { axis: [0, 2, 0], up: 45, lo: -45 } };
const link4 = { id: 'l4', nominal: 1, up: 0, lo: 0, ang: { up: 10, lo: 20 } };
const linkBad = [
  { id: 'l5', nominal: -1 }, { id: 'l6', nominal: 1, up: 0, lo: 1, }, { id: 'l7', nominal: 1, up: 2e4, lo: 0 }, { id: 'l8', nominal: 1, up: 1, lo: 0, sens: 101 },
  { id: 'l9', nominal: 1, up: 1, lo: 0, sens: null }, { id: 'l10', nominal: 1, up: 1, lo: 0, ang: { up: 5, lo: 6 } }, null, 'x',
];
const stack1 = {
  id: 's1', name: 'Stack A', dir: [1, 0, 0], spec: { min: 0, max: 50 }, links: [link1, link2, link3, link4, ...linkBad],
  outputs: [
    { id: 'o1', name: 'Gap', dir: [0, 3, 4], spec: { min: 1 } },
    { id: 'gap', name: '', dir: [0, 0, 2], spec: { max: 2 } },
    { id: 'bad', name: 'x'.repeat(100), dir: [1, 1, 1], spec: { min: 3, max: 2 } },
    { id: 'o4', dir: [0, 0, 0] },
    { id: 'o5', name: 'Y', dir: [0, 1, 0], spec: { min: 1, max: 4 } },
    'notobj',
  ],
};
out.read = [
  S.readStackups(null), S.readStackups({}), S.readStackups([]),
  S.readStackups([stack1], inst),
  S.readStackups([{ id: 's2', name: '', outputs: [{ id: 'gap', dir: [0, 0, 1] }] }], inst),
  S.readStackups([
    { id: 's3', name: 'NoDir', links: [link1] },
    { id: 's4', name: 'BadSpec', dir: [1, 0, 0], spec: { min: 5, max: 2 }, links: [] },
    { id: 's5', name: 'SpecPartial', dir: [1, 0, 0], spec: { min: 5 }, links: [] },
    { id: 's6', name: 'SpecNull', dir: [1, 0, 0], spec: {}, links: [] },
    null, 'x', { id: 's7', name: 'NoDirNoOut', links: [] },
    { id: 's8', name: 'OutOnlyBadDir', outputs: [{ dir: [0, 0, 0] }], dir: [0, 0, 1] },
  ], inst),
  S.readStackups([{ id: 's9', dir: [0, 0, 1], links: Array.from({ length: 110 }, (_, n) => ({ id: 'l' + (n + 1), nominal: n, up: 1, lo: 0 })) }], inst),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
