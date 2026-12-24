// The Node oracle for cam-holder.js (0.16.0), the rest of the module (slice PAR-002): prints the FNV-1a 64 hash of
// each group the Rust test `cam_holder` (apps/partcraft/part/src/cam_holder.rs) compares.
//   node tests/asm_cam_holder_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_holder_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const H = await import(new URL('cam-holder.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e.message }; } };
const mesh = (positions, indices) => ({ positions, indices });

// ---------------------------------------------------------------- newHolder, holderDiscs, toolOutline
const tools = {
  a: { d: 6, fluteLen: 20 },
  b: { d: 10, fluteLen: 5 },
  c: { d: 200, fluteLen: 10 },
  d: { d: 2.3456, fluteLen: 12.34567 },
  e: { d: 0.05, fluteLen: 0 },
  f: { d: 0.1, fluteLen: 100 },
};
out.newHolder = Object.values(tools).map((t) => H.newHolder(t));

const hold = (stickout, shankD, segments) => ({ stickout, shankD, segments });
const hTools = {
  flat: { d: 6, fluteLen: 20, holder: hold(20, null, [{ d0: 40, d1: 40, h: 40 }]) },
  shank: { d: 6, fluteLen: 20, holder: hold(50, null, [{ d0: 10, d1: 10, h: 20 }]) },
  shankD: { d: 6, fluteLen: 20, holder: hold(50, 8, [{ d0: 10, d1: 10, h: 20 }]) },
  coneUp: { d: 6, fluteLen: 20, holder: hold(10, null, [{ d0: 10, d1: 20, h: 30 }]) },
  coneDown: { d: 6, fluteLen: 20, holder: hold(10, null, [{ d0: 20, d1: 10, h: 30 }]) },
  wider: { d: 6, fluteLen: 20, holder: hold(10, null, [{ d0: 10, d1: 10, h: 20 }, { d0: 10, d1: 10, h: 20 }, { d0: 12, d1: 12, h: 5 }]) },
  zero: { d: 6, fluteLen: 20, holder: hold(10, null, [{ d0: 0, d1: 0, h: 5 }]) },
  justOver: { d: 8, fluteLen: 20, holder: hold(20.05, null, [{ d0: 10, d1: 12, h: 4 }]) },
  narrow: { d: 6, fluteLen: 20, holder: hold(5, null, [{ d0: 12, d1: 8, h: 7 }]) },
  none: { d: 6, fluteLen: 20, holder: null },
};
out.discs = Object.fromEntries(Object.entries(hTools).filter(([, t]) => t.holder).map(([k, t]) => [k, H.holderDiscs(t)]));
out.outline = Object.fromEntries(Object.entries(hTools).map(([k, t]) => [k, H.toolOutline(t)]));
out.outlineNoHolder = [
  H.toolOutline({ d: 6, fluteLen: 20 }),
  H.toolOutline({ d: 30, fluteLen: 10 }),
];

// ---------------------------------------------------------------- triTopInDisc, partTop, stockTop
const triCases = [
  [-2, -2, 5, 2, -2, 5, 0, 2, 5, 0, 0, 1],
  [-2, -2, -2, 2, -2, 2, 0, 2, 0, 0, 0, 1],
  [0.5, 0, 7, 5, 0, 0, 0, 5, 0, 0, 0, 1],
  [-2, 0, 0, 2, 0, 10, 0, 5, 0, 0, 0, 1],
  [-10, -10, 5, -8, -10, 5, -9, -8, 5, 0, 0, 1],
  [-2, -1, 3, 0, 2, 4, 2, -1, 5, 0, 0, 2],
  [-2, -1, 3, 0, 2, 4, 2, -1, 5, 0, 0, 0],
  [-2, -1, 3, 0, 2, 4, 2, -1, 5, 0, 0, 10],
  [0, 0, 9, 1, 0, 9, 0, 1, 9, 0, 0, 0.5],
  [3, 3, 1, 5, 3, 2, 4, 5, 3, 0, 0, 1],
  [-2, -1, 3, 0, 2, 4, 2, -1, 5, 1.5, -0.5, 0.75],
];
out.tri = triCases.map((c) => H.triTopInDisc(...c));

const boxMesh = mesh(
  [
    -10, -10, 0, 10, -10, 0, 10, 10, 0, -10, 10, 0,
    -10, -10, 10, 10, -10, 10, 10, 10, 10, -10, 10, 10,
    0, 0, 12, 4, 0, 12, 0, 4, 12,
    0, 0, 6, 0, 5, 6, 5, 0, 6,
  ],
  [
    4, 5, 6, 4, 6, 7,
    0, 2, 1, 0, 3, 2,
    8, 9, 10,
    11, 12, 13,
  ],
);
const tops = [
  [0, 0, 1, -Infinity, false],
  [8, 8, 2, -Infinity, false],
  [0, 0, 1, -Infinity, true],
  [0, 0, 0.5, 11, false],
  [0, 0, 0.5, 13, false],
  [100, 0, 1, -Infinity, false],
  [0, 0, 0, -Infinity, false],
  [0, 0, 100, -Infinity, false],
  [0, 0, 1, 8, false],
  [1, 1, 0.2, -Infinity, true],
  [7, 0, 0.1, 0, true],
];
out.partTop = tops.map(([px, py, r, floor, down]) => H.partTop(boxMesh, px, py, r, floor, down));

const sim = { nx: 40, ny: 40, x0: -10, y0: -10, cell: 0.5, z: new Float64Array(1600).fill(0) };
for (let j = 0; j < 40; j++) for (let i = 0; i < 40; i++) {
  sim.z[j * 40 + i] = (i % 3) + (j % 4) * 0.5 + 0.25 * ((i * j) % 5);
}
const stock = [
  H.stockTop(sim, 0, 0, 1, 0),
  H.stockTop(sim, 0, 0, 1, 0),
  H.stockTop(sim, -8, -8, 0.3, -1),
  H.stockTop(sim, 9, 9, 2, 0),
  H.stockTop(sim, 0, 0, 0.1, 10),
  H.stockTop(sim, 0, 0, -1, 0),
  H.stockTop(sim, 0, 0, 0, -5),
  H.stockTop(sim, 100, 0, 1, 0),
];
// a block's cell set higher after its height was cached (the stock only ever goes down)
sim.z[20 * 40 + 20] = 50;
stock.push(H.stockTop(sim, 0.25, 0.25, 0.8, 0));
out.stockTop = stock;

// ---------------------------------------------------------------- placeOffsets
out.places = {
  none: H.placeOffsets(),
  nullValue: H.placeOffsets(null),
  empty: H.placeOffsets([]),
  one: H.placeOffsets([{ x: 0, y: 0, on: true }]),
  two: H.placeOffsets([{ x: 0, y: 0, on: true }, { x: 10, y: 0, on: true }]),
  off: H.placeOffsets([{ x: 0, y: 0, on: false }, { x: 5, y: 5, on: true }]),
  rounding: H.placeOffsets([{ x: 0, y: 0, on: true }, { x: 0.0004, y: -0.0004, on: true }]),
};

// ---------------------------------------------------------------- createCheck, holderWarnings
const model = { mesh: boxMesh, box: { min: [-10, -10, 0], max: [10, 10, 12] } };
const modelPlaces = { mesh: boxMesh, box: { min: [-10, -10, 0], max: [10, 10, 12] }, places: [{ x: 0, y: 0, on: true }, { x: 10, y: 0, on: true }] };
const toolA = { d: 6, fluteLen: 20, holder: { stickout: 20, shankD: null, segments: [{ d0: 10, d1: 10, h: 20 }] } };
const toolShank = { d: 6, fluteLen: 10, holder: { stickout: 30, shankD: 8, segments: [{ d0: 10, d1: 10, h: 20 }] } };
const segLine = (a, b) => ({ k: 'feed', a, b, f: 600, op: 'o1' });
const runCheck = (tool, m, simv, segs, cap) => {
  const chk = cap === undefined ? H.createCheck({ tool, model: m, sim: simv, segs }) : H.createCheck({ tool, model: m, sim: simv, segs, cap });
  for (const s of segs) chk.step(s);
  return chk.done();
};
const chk = {};
chk.clear = runCheck(toolA, model, null, [segLine([0, 0, 12], [8, 8, 12])]);
chk.hitZero = runCheck(toolA, model, null, [segLine([0, 0, -10], [0, 0, -10])]);
chk.hitPath = runCheck(toolA, model, null, [segLine([-5, 0, -10], [8, 8, -10])]);
chk.shank = runCheck(toolShank, model, null, [segLine([0, 0, 0], [0, 0, 0])]);
chk.undercut = runCheck(toolA, model, null, [segLine([0, 0, 0], [0, 0, 0])]);
chk.capped = runCheck(toolA, model, null, [segLine([0, 0, 12], [8, 8, 12])], 3);
chk.capTwo = runCheck(toolA, model, null, [segLine([0, 0, 12], [8, 8, 12])], 2);
chk.places = runCheck(toolA, modelPlaces, null, [segLine([10, 0, -10], [10, 0, -10])]);
chk.noPlaces = runCheck(toolA, model, null, [segLine([10, 0, -10], [10, 0, -10])]);
chk.clearAway = runCheck(toolA, model, null, [segLine([9, 9, 0], [9, 9, 0])]);
chk.arc = runCheck(toolA, model, null, [
  { k: 'arc', a: [5, 0, 12], b: [0, 5, 12], c: [0, 0, 12], sw: Math.PI / 2, f: 500, op: 'o1' },
  segLine([0, 5, 12], [0, 0, 12]),
]);
const simBox = { nx: 8, ny: 8, x0: -4, y0: -4, cell: 1, z: new Float64Array(64).fill(0) };
simBox.z[3 * 8 + 3] = 18;
chk.stock = runCheck(toolA, model, simBox, [segLine([0, 0, -5], [0, 0, -5])]);
chk.stockClear = runCheck(toolA, model, simBox, [segLine([0, 0, 5], [0, 0, 5])]);
out.check = chk;
out.checkAll = Object.fromEntries(Object.entries(chk).filter(([k]) => k !== 'arc').map(([k, r]) => [k, r]));

out.warnings = {
  clear: H.holderWarnings(chk.clear),
  hitZero: H.holderWarnings(chk.hitZero),
  hitPath: H.holderWarnings(chk.hitPath),
  shank: H.holderWarnings(chk.shank),
  undercut: H.holderWarnings(chk.undercut),
  capped: H.holderWarnings(chk.capped),
  stock: H.holderWarnings(chk.stock),
  neverPart: H.holderWarnings({ status: 'hit', at: [1, 2, 3], depth: 1.234, stickout: 500, clears: 505.5, against: 'part', undercut: false }),
  neverStock: H.holderWarnings({ status: 'hit', at: [-0.004, 2.005, 3.333], depth: 0.005, stickout: 499.9, clears: 500.1, against: 'stock', undercut: true }),
  shankAndCapped: H.holderWarnings({ status: 'shank', shank: { at: [1.005, -2.5, 0.004], depth: 3.14159, from: 12 }, undercut: false, capped: 0.45 }),
};

// ---------------------------------------------------------------- profileFromMesh, flipSegments
const prism = (half, z0, z1) => mesh(
  [-half, -half, z0, half, -half, z0, half, half, z0, -half, half, z0, -half, -half, z1, half, -half, z1, half, half, z1, -half, half, z1],
  [0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7, 4, 5, 6, 4, 6, 7, 0, 2, 1, 0, 3, 2],
);
const stepped = () => {
  const positions = [], indices = [];
  for (let lv = 0; lv <= 9; lv++) {
    const half = 15 - lv;
    positions.push(-half, -half, lv, half, -half, lv, half, half, lv, -half, half, lv);
  }
  for (let lv = 0; lv < 9; lv++) {
    const a = lv * 4, b = (lv + 1) * 4;
    for (let s = 0; s < 4; s++) {
      const s2 = (s + 1) % 4;
      indices.push(a + s, a + s2, b + s2, a + s, b + s2, b + s);
    }
  }
  return mesh(positions, indices);
};
const flat = mesh([-1, -1, 5, 1, -1, 5, 1, 1, 5, -1, 1, 5], [0, 1, 2, 0, 2, 3]);
const prof = {};
prof.box = try_(() => H.profileFromMesh(prism(10, 0, 10), 0, 0));
prof.offset = try_(() => H.profileFromMesh(prism(10, 0, 10), 1, 2));
prof.tall = try_(() => H.profileFromMesh(prism(10, 0, 501), 0, 0));
prof.wide = try_(() => H.profileFromMesh(prism(200, 0, 10), 0, 0));
prof.empty = try_(() => H.profileFromMesh(mesh([], []), 0, 0));
prof.flat = try_(() => H.profileFromMesh(flat, 0, 0));
prof.stepped = try_(() => H.profileFromMesh(stepped(), 0, 0));
const two = mesh(
  [
    -10, -10, 0, 10, -10, 0, 10, 10, 0, -10, 10, 0,
    -10, -10, 10, 10, -10, 10, 10, 10, 10, -10, 10, 10,
    -5, -5, 10, 5, -5, 10, 5, 5, 10, -5, 5, 10,
    -5, -5, 20, 5, -5, 20, 5, 5, 20, -5, 5, 20,
  ],
  [
    0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7,
    8, 9, 13, 8, 13, 12, 9, 10, 14, 9, 14, 13, 10, 11, 15, 10, 15, 14, 11, 8, 12, 11, 12, 15,
  ],
);
prof.two = try_(() => H.profileFromMesh(two, 0, 0));
out.profile = prof;
const segs0 = [{ d0: 10, d1: 12, h: 5 }, { d0: 12, d1: 8, h: 2 }, { d0: 8, d1: 8, h: 3 }];
out.flip = { one: H.flipSegments(segs0), twice: H.flipSegments(H.flipSegments(segs0)), none: H.flipSegments([]) };

// ---------------------------------------------------------------- savedHolders, saveHolder, namedHolders
const holderOf = (name, stickout = 30, d = 10) => ({ name, stickout, segments: [{ d0: d, d1: d, h: 20 }] });
const mkStore = (raw) => {
  const map = new Map();
  if (raw !== undefined) map.set(H.HOLDERS_KEY, raw);
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => { map.set(k, v); },
    map,
  };
};
const st = {};
st.empty = H.savedHolders(mkStore());
st.valid = H.savedHolders(mkStore(JSON.stringify([holderOf('A'), { bad: 1 }, holderOf(''), holderOf('B', 40), holderOf('C', 10, 20)])));
st.badJson = H.savedHolders(mkStore('{bad'));
st.object = H.savedHolders(mkStore(JSON.stringify({ A: holderOf('A') })));
st.emptyString = H.savedHolders(mkStore(''));
st.tooLong = H.savedHolders(mkStore('[' + ' '.repeat(500001) + ']'));
st.noStore = H.savedHolders(null);
const many = Array.from({ length: 205 }, (_, i) => holderOf('H' + i, 10 + i));
st.many = H.savedHolders(mkStore(JSON.stringify(many))).length;
st.manyFirstLast = [H.savedHolders(mkStore(JSON.stringify(many)))[0], H.savedHolders(mkStore(JSON.stringify(many)))[199]];
const saveStore1 = mkStore();
const saveStore2 = mkStore(JSON.stringify([holderOf('A', 30), holderOf('B', 40)]));
const saveStoreFull = mkStore(JSON.stringify(Array.from({ length: 200 }, (_, i) => holderOf('H' + i))));
const saves = {
  noStore: H.saveHolder(holderOf('A'), null),
  noName: H.saveHolder(holderOf(''), saveStore1),
  newName: H.saveHolder(holderOf('A'), saveStore1),
  after: JSON.parse(saveStore1.getItem(H.HOLDERS_KEY)),
  replace: H.saveHolder(holderOf('A', 55), saveStore1),
  afterReplace: JSON.parse(saveStore1.getItem(H.HOLDERS_KEY)),
  addSecond: H.saveHolder(holderOf('C', 25), saveStore1),
  afterSecond: JSON.parse(saveStore1.getItem(H.HOLDERS_KEY)),
  full: H.saveHolder(holderOf('New'), saveStoreFull),
  fullAfter: H.savedHolders(saveStoreFull).length,
  bad: try_(() => H.saveHolder({ name: 'X', stickout: 10, segments: [] }, saveStore1)),
  replaceExisting: H.saveHolder(holderOf('B', 45), saveStore2),
  afterExisting: JSON.parse(saveStore2.getItem(H.HOLDERS_KEY)),
};
st.save = saves;
const toolList = [
  { id: 't1', holder: holderOf('A', 30) },
  { id: 't2', holder: holderOf('B', 40) },
  { id: 't3' },
  { id: 't4', holder: holderOf('A', 99) },
  { id: 't5', holder: holderOf('', 12) },
  { id: 't6', holder: null },
];
const namedStore = mkStore(JSON.stringify([holderOf('C', 20), holderOf('A', 70), holderOf('D', 15)]));
st.namedTools = H.namedHolders(toolList, namedStore).map((h) => [h.name, h.stickout]);
st.namedNoStore = H.namedHolders(toolList, null).map((h) => [h.name, h.stickout]);
st.namedEmpty = H.namedHolders([], namedStore).map((h) => [h.name, h.stickout]);
out.holders = st;

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
