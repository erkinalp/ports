// The Node oracle for slice PAR-009 (sheet-mesh 3/5): the rest of sheetmetal.js (the type tables and defaults, the
// limits, the predicates, the segment plan and reliefs, flangeLengthTo/upToLength, the bend order, bend table and CSV,
// lineChain, bentProfile/flatOfProfile and the reader readSheet for all thirteen sheet types) with the sheet-form.js
// number checks it calls. Prints the FNV-1a 64 hash of each group the Rust test `sheetmetal` (tests/sheetmetal_oracle.rs)
// compares.
//   node tests/asm_sheetmetal_oracle.mjs <app dir>
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_sheetmetal_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e.message }; } };

const S = await import(new URL('sheetmetal.js', appDir).href);
const D = await import(new URL('design-features.js', appDir).href);

// ---------------------------------------------------------------- the tables, limits and defaults
out.tables = {
  types: S.SHEET_TYPE_LIST,
  base: S.SHEET_BASE,
  exact: S.SHEET_EXACT_ONLY,
  starts: S.SHEET_STARTS,
  hems: S.HEMS,
  corners: S.CORNERS,
  segmentsMax: S.SEGMENTS_MAX,
  seams: S.SEAMS,
  seamReliefs: S.SEAM_RELIEFS,
  tableKinds: S.TABLE_KINDS,
  tableMaxRows: S.TABLE_MAX_ROWS,
  reliefs: S.RELIEFS,
  limits: S.LIMITS,
  defaults: Object.fromEntries(S.SHEET_TYPE_LIST.map((k) => [k, S.SHEET_DEFAULTS[k]()])),
};

// ---------------------------------------------------------------- the predicates
const P = (features) => ({ features });
const parts = [
  P([]),
  P([{ type: 'sheetbase' }, { type: 'sheetflange' }, { type: 'sheetflange', segments: [{ start: 0, width: 10, length: 5, angle: 90 }] }]),
  P([{ type: 'sheetcorner', corner: 'trim' }, { type: 'sheetconvert', bendR: 3 }, { type: 'sheetflange', relief: 'slit' }]),
  P([{ type: 'sheetflange', profile: 'sk1' }, { type: 'sheetflange', unfold: 'k', ownK: 0.3 }, { type: 'sheetflange', upTo: { kind: 'sketch' } }]),
  P([{ type: 'sheetform' }, { type: 'sheetjoin' }, { type: 'sheetflange', table: { kind: 'k', rows: [] } }]),
  P([{ type: 'sheetconvert' }, { type: 'sheethem' }]),
  P([{ type: 'extrude' }, { type: 'toString' }]),
];
out.predicates = parts.map((p) => ({
  flangeSegments: S.usesFlangeSegments(p),
  rebend: S.usesRebend(p),
  slit: S.usesSlitRelief(p),
  profile: S.usesFlangeProfile(p),
  ownBend: S.usesSheetOwnBend(p),
  upTo: S.usesFlangeUpTo(p),
  form: S.usesSheetForm(p),
  join: S.usesSheetJoin(p),
  metal: S.usesSheetMetal(p),
  newer: S.usesSheetNewer(p),
}));

// ---------------------------------------------------------------- the segments on one edge
const sp = (segments, len, gap) => try_(() => S.segmentPlan(segments, len, gap));
out.segmentPlan = [
  sp([], 100, 0.5),
  sp([{ start: 0, width: 20, length: 5, angle: 90 }], 100, 0.5),
  sp([{ start: 40, width: 20 }, { start: 0, width: 20 }, { start: 20, width: 20 }], 100, 0.5),
  sp([{ start: 40, width: 20 }, { start: 0, width: 20 }, { start: 19, width: 20 }], 100, 0.5),
  sp([{ start: 40, width: 20 }, { start: 0, width: 20 }, { start: 10.2, width: 20 }], 100, 0.5),
  sp([{ start: 0, width: 20 }, { start: 90, width: 20 }], 100, 0.5),
  sp([{ start: 0, width: 20 }, { start: 20.2, width: 20 }], 100, 0.5),
  sp([{ start: 0.1, width: 99.9 }], 100, 0.5),
];
out.segmentReliefs = [
  S.segmentReliefs([{ start: 10, width: 20 }, { start: 50, width: 20 }], [0, 1], 100, 2),
  S.segmentReliefs([{ start: 20, width: 20 }, { start: 0, width: 20 }, { start: 40, width: 20 }], [1, 0, 2], 100, 3),
  S.segmentReliefs([{ start: 0, width: 100 }], [0], 100, 2),
  S.segmentReliefs([{ start: 10, width: 34 }, { start: 46, width: 20 }], [0, 1], 100, 4),
  S.segmentReliefs([{ start: 10, width: 10 }, { start: 20, width: 10 }], [0, 1], 100, 4),
];
out.freeSegment = [
  S.freeSegment([], 100, 1, 10, 90),
  S.freeSegment([{ start: 40, width: 20 }], 100, 1, 10, 90),
  S.freeSegment([{ start: 0, width: 98 }], 100, 2, 10, 90),
  S.freeSegment([{ start: 50, width: 10 }, { start: 70, width: 10 }], 100, 2, 10, 90),
  S.freeSegment([{ start: 0, width: 10 }, { start: 20, width: 10 }], 25, 1, 10, 45),
];

// ---------------------------------------------------------------- the leg up to a point
out.flangeLengthTo = [
  S.flangeLengthTo([0, 0, 0], [0, 1, 0], [3, 10, 0], 0),
  S.flangeLengthTo([1, 2, 3], [1, 1, 0], [4, 6, 3], 1.5),
  S.flangeLengthTo([0, 0, 0], [-1, 0, 0], [5, 0, 0], -2),
];
const upCase = (f, measure) => try_(() => S.upToLength(f, measure));
out.upToLength = [
  upCase({ length: 20 }, () => 99),
  upCase({ upTo: { kind: 'sketch' }, length: 20 }, () => 33.5),
  upCase({ upTo: { kind: 'sketch' }, length: 20 }, () => 0.005),
  upCase({ upTo: { kind: 'sketch' }, length: 20 }, () => 2e5),
  upCase({ upTo: { kind: 'sketch' }, length: 20.123456 }, () => { throw new Error('its point is gone'); }),
];

// ---------------------------------------------------------------- the bend order and the bend table
out.bendOrder = {
  clean: [
    S.cleanBendOrder(null),
    S.cleanBendOrder([]),
    S.cleanBendOrder(['a', 'b', 'a', '', 'x'.repeat(81), 5, 'c']),
    S.cleanBendOrder(Array.from({ length: 5005 }, (_, i) => 'i' + i)).length,
  ],
  ids: (() => {
    const b = [{ fid: 'f1' }, { fid: 'f1' }, { fid: 'f2' }, {}, { fid: '' }, { fid: 'f3' }];
    S.bendIds(b, null);
    return b;
  })(),
  idsFids: (() => {
    const b = [{ fid: 'zz' }, { fid: 'zz' }, { fid: 'zz' }];
    S.bendIds(b, ['g1', 'g1', 'g2']);
    return b;
  })(),
  order: S.orderBends(
    [{ id: 'a', name: 'A', angle: 90 }, { id: 'b', name: 'B', angle: 45 }, { id: 'c', name: 'C', angle: 30 }],
    ['c', 'x', 'a', 'c'],
  ),
  orderRest: S.orderBends([{ name: 'A' }, { id: 'b', name: 'B' }], ['b']),
  move: S.moveBend([{ id: 'a' }, { id: 'b' }, { id: 'c' }], ['a', 'b', 'c'], 1, -1),
  moveOut: S.moveBend([{ id: 'a' }, { id: 'b' }], ['a', 'b'], 0, -1),
  note: [
    S.bendNote({ no: 1, up: true, angle: 90, r: 2 }, { up: 'UP', down: 'DOWN' }),
    S.bendNote({ up: false, angle: 45.555, r: 1.23456 }, { up: 'UP', down: 'DOWN' }),
    S.bendNote({ no: 12, up: true, angle: 180, r: 0 }, { up: 'UP', down: 'DOWN' }),
  ],
};
const head = { no: 'No', name: 'Name', dir: 'Dir', angle: 'Angle', r: 'R', ba: 'BA', ded: 'Deduction', t: 't', k: 'k', table: 'Table' };
const words = { up: 'UP', down: 'DOWN' };
const bends = [
  { no: 1, name: 'BaseFlange 1', up: true, angle: 90, r: 2, ba: 4.3, deduction: 1.7 },
  { no: 2, name: 'He, "Q"', up: false, angle: 180, r: 1.5, ba: 3.3, deduction: null },
];
out.bendTableCsv = [
  S.bendTableCsv(bends, { t: 2, k: 0.44 }, head, words),
  S.bendTableCsv(bends, { t: 2, k: 0.44, table: { kind: 'allowance' } }, head, words),
  S.bendTableCsv([], { t: 1.5, k: 0 }, head, words),
];

// ---------------------------------------------------------------- the bend tables
out.cleanTable = [
  S.cleanTable(null),
  S.cleanTable({}),
  S.cleanTable({ kind: 'x', rows: [[1, 2, 3, 4]] }),
  S.cleanTable({ kind: 'k', rows: [[1, 2, 90, 0.4], [2, 3, 45, 0.5]] }),
  S.cleanTable({ kind: 'k', rows: [[1, 2, 90, 2]] }),
  S.cleanTable({ kind: 'deduction', rows: [[1, 2, 180, 0.5]] }),
  S.cleanTable({ kind: 'deduction', rows: [[1, 2, 179.99, 0.5]] }),
  S.cleanTable({ kind: 'allowance', rows: [[0, 2, 90, 1]] }),
  S.cleanTable({ kind: 'allowance', rows: [[1, 2, 331, 1]] }),
  S.cleanTable({ kind: 'allowance', rows: [[1, 2, 90, 1, 5]] }),
  S.cleanTable({ kind: 'allowance', rows: [[1, 2, 90, '1']] }),
  S.cleanTable({ kind: 'allowance', rows: Array.from({ length: 501 }, () => [1, 2, 90, 1]) }),
];
out.parseTableText = [
  S.parseTableText('', 'k'),
  S.parseTableText('thickness, radius, angle, value\n1, 2, 90, 0.4\n2;3;45;0,5', 'k'),
  S.parseTableText('1\t2\t90\t0,44\n', 'k'),
  S.parseTableText('1,2,90', 'k'),
  S.parseTableText('1,2,x,4', 'k'),
  S.parseTableText('1,2,90,2', 'k'),
  S.parseTableText('0,2,90,1', 'allowance'),
  S.parseTableText('1,2,90,1\nabc def\n', 'allowance'),
  S.parseTableText('1 2 90 0.5\n2 3 45 0.8', 'deduction'),
];
out.tableText = [S.tableText(null), S.tableText({ rows: [[1, 2, 90, 0.4], [2, 3, 45, 0.5]] }), S.tableText({ rows: [] })];

// ---------------------------------------------------------------- the chain and the bent profile
out.lineChain = [
  S.lineChain([]),
  S.lineChain([[[0, 0], [10, 0]]]),
  S.lineChain([[[0, 0], [10, 0]], [[20, 0], [10, 0]], [[20, 0], [20, 5]]]),
  S.lineChain([[[0, 0], [10, 0]], [[10, 0], [0, 0]]]),
  S.lineChain([[[0, 0], [10, 0]], [[10, 0], [20, 0]], [[10, 0], [10, 5]]]),
  S.lineChain([[[0, 0], [10, 0]], [[20, 0], [30, 0]]]),
  S.lineChain([[[0, 0], [10, 0]], [[10, 0], [10, 5]], [[10, 5], [0, 5]], [[0, 5], [0, 0]]]),
];
const bpCase = (pts, t, r, side) => try_(() => S.bentProfile(pts, { t, r, side }));
out.bentProfile = [
  bpCase([[0, 0], [10, 0]], 2, 2, 1),
  bpCase([[0, 0], [10, 0], [10, 10]], 2, 2, 1),
  bpCase([[0, 0], [10, 0], [10, 10], [20, 10]], 1.5, 1, -1),
  bpCase([[0, 0], [10, 0], [0, 10]], 2, 2, 1),
  bpCase([[0, 0], [10, 0], [10, 0]], 2, 2, 1),
  bpCase([[0, 0], [10, 0], [20, 0]], 2, 2, 1),
  bpCase([[0, 0], [10, 0], [0, 0]], 2, 2, 1),
  bpCase([[0, 0], [2, 0], [2, 2]], 2, 2, 1),
  bpCase([[0, 0]], 2, 2, 1),
];
const bpa = S.bentProfile([[0, 0], [10, 0], [10, 10]], { t: 2, r: 2, side: 1 });
out.flatOfProfile = [
  S.flatOfProfile(bpa, 2, 0.44),
  S.flatOfProfile(bpa, 2, 0),
  S.flatOfProfile(S.bentProfile([[0, 0], [10, 0], [10, 10], [20, 10]], { t: 1.5, r: 1, side: -1 }), 1.5, 0.3),
];

// ---------------------------------------------------------------- readSheet for every sheet type
const ids = new Set(['sk1', 'sk2', 'p1', 'e1', 'f1', 'f2']);
const types = new Map([['sk1', 'sketch'], ['sk2', 'sketch'], ['p1', 'point'], ['e1', 'extrude'], ['f1', 'sheetbase'], ['f2', 'sheetflange']]);
const NAME_RE = /^f\d{1,16}\.[a-z]+(:[A-Za-z0-9_:-]{1,40})?([@~]f\d{1,16}(#(\d{1,4}|m))?){0,24}$/;
const goodName = (n) => typeof n === 'string' && n.length <= 400 && NAME_RE.test(n);
const nameFeatures = (name) => {
  const set = new Set();
  const m = /^(f\d+)\./.exec(name || '');
  if (m) set.add(m[1]);
  for (const k of String(name || '').matchAll(/[@~](f\d+)/g)) set.add(k[1]);
  return [...set];
};
const dc = { ids, types, goodName, nameFeatures, readPlane() {}, readDir() {} };
const R = D.makeReaders(dc);
const rs = (f) => {
  const g = { name: 'F' };
  try {
    return { ok: S.readSheet(f, g, dc, R), g };
  } catch (e) {
    return { error: e.message, g };
  }
};
const edge = { faces: ['f1.end', 'f1.start'], at: [0, 0, 0] };
const ownBase = { type: 'sheetform', sketch: 'sk1', face: null, shape: 'own', diameter: 8, depth: 1.5, top: 4, length: 20, width: 4, height: 3, angle: 0, flip: false };
out.readSheet = [
  rs({ type: 'sheetbase', sketch: 'sk1', t: 2, r: 2, k: 0.44, depth: 50, reverse: true, table: { kind: 'k', rows: [[2, 2, 90, 0.44]] }, bendOrder: ['b1', 'b1', '', 'x'] }),
  rs({ type: 'sheetbase', sketch: 'sk2', t: 2, r: 2, k: 0.44, depth: 50 }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, flip: false, offsets: [0, 0], relief: 'rect', reliefWidth: 2, profile: 'sk1', unfold: 'k', ownK: 0.3 }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, flip: false, offsets: [0, 0], relief: 'rect', reliefWidth: 2, unfold: 'allowance', ownBa: 3.2, upTo: { kind: 'sketch', sketch: 'sk1', entity: 'p1' }, upOffset: 1 }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, offsets: [0, 0], relief: 'rect', reliefWidth: 2, segments: [{ start: 0, width: 10, length: 5, angle: 90 }, { start: 12, width: 8, length: 6, angle: 45 }], upTo: { kind: 'ref', feature: 'p1' } }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, offsets: [0, 0], relief: 'slit', reliefWidth: 2 }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, offsets: [0, 0], relief: 'rect', reliefWidth: 2, profile: 'e1' }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, offsets: [0, 0], relief: 'rect', reliefWidth: 2, unfold: 'k', ownK: 0.7 }),
  rs({ type: 'sheetflange', edge, angle: 90, length: 20, offsets: [0, 0], relief: 'rect', reliefWidth: 2, upTo: { kind: 'ref', feature: 'gone' }, upOffset: 0 }),
  rs({ type: 'sheetcontour', edge, sketch: 'sk1', flip: true, offsets: [1, 2] }),
  rs({ type: 'sheetcontour', edge, sketch: 'sk2', flip: false, offsets: [1, 2, 3] }),
  rs({ type: 'sheetmiter', edges: [edge, { faces: ['f1.end', 'f1.start'] }], angle: 90, length: 20, flip: true, gap: 0.5 }),
  rs({ type: 'sheetmiter', edges: [], angle: 90, length: 20, gap: 0.5 }),
  rs({ type: 'sheethem', edge, hem: 'teardrop', length: 10, gap: 1, r: 1, angle: 210, flip: false, offsets: [0.5, 0.5] }),
  rs({ type: 'sheethem', edge, hem: 'closed', length: 10, gap: 1, r: 1, angle: 180, offsets: [0, 0] }),
  rs({ type: 'sheetjog', sketch: 'sk1', offset: 10, angle: 90, r: null, flip: false, swap: true }),
  rs({ type: 'sheetjog', sketch: 'sk1', offset: 10, angle: 90, r: 2.5 }),
  rs({ type: 'sheetbend', sketch: 'sk1', angle: 90, r: null, flip: true, swap: false }),
  rs({ type: 'sheetbend', sketch: 'sk1', angle: 171, r: 2 }),
  rs({ type: 'sheetcorner', flanges: ['f1', 'f2'], corner: 'miter', gap: 0.2 }),
  rs({ type: 'sheetcorner', flanges: ['f1', 'nope'], corner: 'miter', gap: 0.2 }),
  rs({ type: 'sheetcorner', flanges: [], corner: 'trim', gap: 0.2 }),
  rs({ type: 'sheetrip', edge: null, sketch: 'sk1', gap: null }),
  rs({ type: 'sheetrip', edge, sketch: null, gap: 0.5 }),
  rs({ type: 'sheetrip', edge, sketch: 'sk1', gap: 101 }),
  rs({ type: 'sheetform', sketch: 'sk1', face: null, shape: 'dimple', diameter: 8, depth: 1.5, top: 4, length: 20, width: 4, height: 3, angle: 0, flip: false }),
  rs({ type: 'sheetform', sketch: 'sk1', face: { name: 'f1.end', at: [0, 0, 0] }, shape: 'knockout', diameter: 20, depth: 1.5, top: 4, length: 20, width: 4, height: 3, angle: 0, flip: false, tabs: 3, tabWidth: 2, offset: 0.5 }),
  rs({ ...ownBase, outline: null, form: 'o', loops: [[[0, 0], [5, 0], [5, 5]]], lean: 30, open: true }),
  rs({ ...ownBase, outline: null, form: 'o', loops: [[[0, 0], [5, 0]]], lean: 30, open: true }),
  rs({ ...ownBase, shape: 'nope' }),
  rs({ type: 'sheetjoin', edges: [edge], r: null }),
  rs({ type: 'sheetjoin', edges: [edge, { faces: ['f1.end', 'f1.start'] }, { faces: ['f1.end', 'f1.start'] }], r: 2 }),
  rs({ type: 'sheetseam', edges: [edge], seam: 'second', gap: 0.2, relief: 'round', size: 4 }),
  rs({ type: 'sheetseam', edges: [edge], seam: 'x', gap: 0.2, relief: 'none', size: 4 }),
  rs({ type: 'sheetconvert', face: { name: 'f1.end', at: [0, 0, 0] }, r: 2, k: 0.44, table: { kind: 'allowance', rows: [[2, 2, 90, 3]] }, bendOrder: ['z'], bendR: 3.5, bends: [{ at: edge, r: 2.5 }] }),
  rs({ type: 'sheetconvert', face: null, r: 2, k: 0.44, bends: [{ at: { name: 'f1.end' }, r: 2.5 }] }),
  rs({ type: 'sheetconvert', face: null, r: 2, k: 0.44, bendR: 1001 }),
  rs({ type: 'sheetconvert', face: null, r: 2, k: 0.44 }),
];

for (const [k, v] of Object.entries(out)) {
  console.log(k, fnv(JSON.stringify(v)));
}
