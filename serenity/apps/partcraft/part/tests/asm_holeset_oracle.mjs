// The Node oracle for `asm_holeset`'s reader and helpers (asm-holeset-read.js): prints the FNV-1a 64 hash of the JSON of
// each case the Rust test `holeset_reads_like_the_js` compares. Run from the crate directory:
//   node tests/asm_holeset_oracle.mjs /path/to/js-apps/partcraft/app/asm-holeset-read.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-holeset-read.js', import.meta.url));
const K = await import(pathToFileURL(jsArg).href);
const { holeSetOf, forgetHoleSet, holeSetDrop, placeHoleSets, readOpts, readHoleSets } = K;

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const ident = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const tr = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];

const insts = [];
for (let n = 1; n <= 9; n++) insts.push({ id: 'i' + n, part: 'p1', name: 'P' + n, place: tr(n * 10, 0, 0) });
insts[3].pat = 'a1'; // i4 is a pattern copy
insts[4].mir = 'm1'; // i5 is a mirror copy
const asm = { parts: { p1: { name: 'P', part: {} } }, instances: insts, joints: [] };

const raw = [
  {
    id: 'h1', name: 'Screws', inst: 'i1', seed: { key: 'f1.hole', at: [1, 2, 3], n: [0, 0, 2] }, holes: 'pattern', off: ['a', '', 5, 'b'],
    opts: { series: 'inch', screw: ' M3\u0001 ', size: '', length: 10, headWasher: false, nutWasher: true, past: 0, engage: 2, thread: true, clearance: 0.3 },
    items: [{ key: 'k1', sig: 's1', insts: ['i2'], rel: [tr(1, 2, 3)] }, { key: 'k2', sig: 's2', insts: ['i3', 'i6'], rel: [tr(0, 1, 0), ident] }],
  },
  {
    id: 'h2', name: '', inst: 'i7', seed: { key: '', at: [0, 0, 0], n: [1, 0, 0] }, holes: 'face', off: [],
    opts: { series: 'metric', past: -1, engage: 0, clearance: 0.5, length: -2 },
    items: [{ key: 'r', sig: 'repeat', insts: ['i8'], rel: [ident] }], repeat: { source: 'i9' },
  },
  { id: 'h3', name: 'Bad', inst: 'i99', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [] },
  { id: 'h4', name: 'Bad', inst: 'i1', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [{ key: 'k', sig: 's', insts: ['i2'], rel: [ident] }] },
  { id: 'x5', name: 'Bad', inst: 'i1', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [] },
  { id: 'h6', name: 'Bad', inst: 'i1', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [] },
  { id: 'h7', name: 'Bad', inst: 'i1', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [{ key: 'k', sig: 's', insts: ['i6'], rel: [ident] }], repeat: { source: 'i4' } },
  { id: 'h8', name: 'Bad', inst: 'i1', seed: { key: 'k', at: [0, 0, 0], n: [0, 1, 0] }, holes: 'face', items: [{ key: 'k', sig: 's', insts: ['i2', 'i3'], rel: [ident, ident] }], repeat: { source: 'i6' } },
];
let idn = 0;
const take = (v, re) => {
  if (re.source.startsWith('^h')) re = /^h\d{1,9}$/;
  if (typeof v !== 'string' || !re.test(v)) throw new Error('bad id');
  return v;
};
const notes = { dropped: 0 };
const sets = readHoleSets(raw, asm, take, notes);
if (sets.length) asm.holeSets = sets;
console.log('sets', hash(JSON.stringify(sets)));
console.log('notes', hash(JSON.stringify(notes)));
console.log('marks', hash(JSON.stringify(asm.instances.map((i) => i.hs || null))));
console.log('opts', hash(JSON.stringify([
  readOpts(null), readOpts('x'), readOpts({}), readOpts(raw[0].opts), readOpts(raw[1].opts), readOpts({ headWasher: 0, nutWasher: null, thread: 1, screw: 'M4', size: 'M4x10', length: 0 }),
])));
console.log('of', hash(JSON.stringify([holeSetOf(asm, 'i2')?.id || null, holeSetOf(asm, 'i9')?.id || null, holeSetOf(asm, 'i8')?.id || null])));

// placeHoleSets: the i2 copy is moved by the set's relative matrix from i1's place
const world = new Map(asm.instances.map((i) => [i.id, i.place]));
placeHoleSets(asm, world);
console.log('placed', hash(JSON.stringify({
  world: [...world.entries()],
  places: asm.instances.map((i) => i.place),
})));

// drops
const a2 = JSON.parse(JSON.stringify(asm));
const d1 = holeSetDrop(a2, 'i3');
console.log('drop_item', hash(JSON.stringify({ out: d1, sets: a2.holeSets, marks: a2.instances.map((i) => i.hs || null) })));
const a3 = JSON.parse(JSON.stringify(asm));
const d2 = holeSetDrop(a3, 'i1');
console.log('drop_host', hash(JSON.stringify({ out: d2, sets: a3.holeSets || null, marks: a3.instances.map((i) => i.hs || null) })));
const a4 = JSON.parse(JSON.stringify(asm));
const d3 = holeSetDrop(a4, 'i9');
console.log('drop_repeat_source', hash(JSON.stringify({ out: d3, sets: a4.holeSets || null, marks: a4.instances.map((i) => i.hs || null), repeat: a4.holeSets?.[0]?.repeat || null })));
const a5 = JSON.parse(JSON.stringify(asm));
forgetHoleSet(a5, a5.holeSets[0]);
console.log('forget', hash(JSON.stringify({ sets: a5.holeSets || null, marks: a5.instances.map((i) => i.hs || null) })));
