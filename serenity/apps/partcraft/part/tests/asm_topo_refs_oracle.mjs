// The Node oracle for the rest of `topo-refs.js` (tables, refOf, find, nearest, describe, resolveList): prints the FNV-1a
// 64 hash of each case the Rust test `topo_ref_tables_match_the_js_under_node` compares.
//   node tests/asm_topo_refs_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const TR = await import(new URL('topo-refs.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const regen = {
  faces: [
    { name: 'f1.side', at: [0, 1.23456789, 0], type: 'plane', area: 100, n: [0, 0, 1] },
    { name: 'f2.axis', at: [1, 2, 3], type: 'cyl', area: 50.5, axis: { o: [1, 2, 3], d: [0, 0, 1] }, r: 4 },
    { name: 'f3.radius', at: [0, 0, 0], type: 'cyl', area: 1, r: 0 },
    { name: '?', at: [0, 0, 0], type: 'plane', area: 1 },
    { at: [0, 0, 0], type: 'plane', area: 1 },
    { name: 'f4.none', type: 'plane', area: 1 },
    null,
  ],
  edges: [
    { faces: ['F2', 'F1'], at: [5, 0, 0], a: [0, 0, 0], b: [10, 0, 0], len: 10, type: 'line' },
    { faces: ['F3', 'F2'], at: [10, 2.5, 0], a: [10, 0, 0], b: [10, 5, 0], len: 5, type: 'line' },
    { faces: ['F1', 'F4'], at: [0, 0.00005, 0], a: [0.00005, 0, 0], b: [0, 5, 0], len: 5, type: 'arc', circ: { c: [0, 1, 0], n: [1, 0, 0], r: 2 } },
    { faces: ['?', 'F1'], at: [0, 0, 0], a: [0, 0, 0], b: [1, 0, 0], len: 1, type: 'line' },
    { faces: ['F1'], at: [0, 0, 0], a: [0, 0, 0], b: [1, 0, 0], len: 1, type: 'line' },
    { faces: ['F1', 'F5'], at: [0, 0, 0], a: [0, 0, 0], len: 1, type: 'line' },
    null,
  ],
};
const T = TR.tables(regen);
const out = {};
out.tables = T;
out.empty = [TR.tables(null), TR.tables({}), TR.tables({ faces: [], edges: [] })];
out.refOf = [
  TR.refOf('face', T.faces[0]), TR.refOf('edge', T.edges[0]), TR.refOf('vertex', T.vertices[0]),
  (() => { try { TR.refOf('bad', T.faces[0]); return 'ok'; } catch (e) { return e.message; } })(),
];
out.find = [
  TR.find('face', T, { name: 'f1.side', at: [0, 1, 0] }), TR.find('face', T, { name: 'f2.axis', at: [1, 2, 3] }),
  TR.find('face', T, { name: 'none', at: [0, 0, 0] }), TR.find('edge', T, { name: 'F1|F2', at: [0, 4, 0] }),
  TR.find('vertex', T, { name: T.vertices[0]?.name || 'x', at: [0, 100, 0] }),
  TR.nearest('face', T, [0, 1, 0], 10), TR.nearest('face', T, [0, 1, 0], 0.5), TR.nearest('edge', T, [9, 1, 0]),
  TR.nearest('vertex', T, [10, 0, 0]), TR.nearest('face', T, [0, 0, 0], 1),
];
out.describe = [
  TR.describe('face', T.faces[0]), TR.describe('face', T.faces[1]), TR.describe('face', T.faces[2]),
  TR.describe('edge', T.edges[0]), TR.describe('edge', T.edges[2]),
  TR.describe('vertex', T.vertices[0]),
];
const part = { features: [{ id: 'f1' }, { id: 'f2' }, { id: 'f3' }] };
const list = [{ name: 'f1.side', at: [0, 1, 0] }, { name: 'f2.axis', at: [1, 2, 3] }, { name: 'f9.side', at: [0, 0, 0] }, { name: 'f1.other@f2#1', at: [0, 0, 0] }];
out.resolve = [
  TR.resolveList('face', list, T, part, 2), TR.resolveList('face', list, T, part, 3), TR.resolveList('face', list, T, part, 1),
  TR.resolveList('edge', [{ name: 'F1|F2', at: [0, 4, 0] }], T, part, 2), TR.resolveList('face', [], T, part, 2),
  TR.resolveList('face', list, T, { features: [{ id: 'f1' }] }, 5),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
