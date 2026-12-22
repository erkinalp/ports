// The Node oracle for `part_notes::nearest_on` / `sketch_holds` (part-notes.js nearestOn, sketchHolds): prints the
// FNV-1a 64 hash of each case the Rust test `note_follow_helpers_match_the_js_under_node` compares.
//   node tests/asm_notes_follow_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const PN = await import(new URL('part-notes.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.nearest = [
  PN.nearestOn('vertex', { at: [1, 2, 3] }, [4, 5, 6]),
  PN.nearestOn('face', { type: 'plane', at: [0, 0, 0], n: [0, 0, 1] }, [1, 2, 3]),
  PN.nearestOn('face', { type: 'plane', at: [0, 0, 0], n: [0, 0, 1] }, [1, 2, -3]),
  PN.nearestOn('face', { type: 'cyl', at: [5, 5, 5] }, [1, 2, 3]),
  PN.nearestOn('face', { type: 'plane', at: [0, 0, 0] }, [1, 2, 3]),
  PN.nearestOn('edge', { circ: { c: [0, 0, 0], n: [0, 0, 1], r: 2 }, at: [2, 0, 0] }, [3, 0, 0]),
  PN.nearestOn('edge', { circ: { c: [0, 0, 0], n: [0, 0, 1], r: 2 }, at: [2, 0, 0] }, [0, 0, 5]),
  PN.nearestOn('edge', { circ: { c: [0, 0, 0], n: [0, 0, 1], r: 2 }, at: [2, 0, 0] }, [3, 4, 7]),
  PN.nearestOn('edge', { a: [0, 0, 0], b: [10, 0, 0], at: [5, 0, 0] }, [5, 3, 0]),
  PN.nearestOn('edge', { a: [0, 0, 0], b: [10, 0, 0], at: [5, 0, 0] }, [-2, 1, 0]),
  PN.nearestOn('edge', { a: [0, 0, 0], b: [10, 0, 0], at: [5, 0, 0] }, [20, 1, 0]),
  PN.nearestOn('edge', { a: [1, 1, 1], b: [1, 1, 1], at: [1, 1, 1] }, [5, 5, 5]),
  PN.nearestOn('face', { type: 'plane', at: [0, 0, 0], n: [1, 0, 0] }, [3, 4, 5]),
];
const part = {
  features: [
    { id: 'f1', type: 'sketch', sketch: { entities: [{ id: 'e1' }, { id: 'e2' }], texts: [{ id: 't1' }] } },
    { id: 'f2', type: 'extrude' },
    { id: 'f3', type: 'sketch', sketch: { entities: null, texts: [{ id: 't2' }] } },
    { id: 'f4', type: 'sketch' },
    { id: 'f5', type: 'sketch', sketch: { entities: [{ id: 'e1' }] } },
  ],
};
const ref = (feature, item) => ({ feature, ...(item !== undefined ? { item } : {}) });
out.holds = [
  PN.sketchHolds(part, ref('f1')), PN.sketchHolds(part, ref('f1', 'O')), PN.sketchHolds(part, ref('f1', 'e1')), PN.sketchHolds(part, ref('f1', 't1')),
  PN.sketchHolds(part, ref('f1', 'x')), PN.sketchHolds(part, ref('f2')), PN.sketchHolds(part, ref('f9')), PN.sketchHolds(part, ref('f3', 'x')),
  PN.sketchHolds(part, ref('f4', 'x')), PN.sketchHolds(part, ref('f5', 'e1')), PN.sketchHolds(part, { feature: 'f1', item: '' }),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
