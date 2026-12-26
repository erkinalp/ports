// The Node oracle for slice 1/5 of sheet-mesh.js (the maps, clipping, section polygons, the sheet state and the edge
// finders): prints the FNV-1a 64 hash of each group the Rust test `sheet_mesh` (tests/sheet_mesh_oracle.rs) compares.
//   node tests/asm_sheet_mesh_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
// The inner functions of installSheetMesh are reached by appending one capture hook to a temporary copy of the module
// in the app directory (removed at once); the module itself is not changed.
import { readFileSync, writeFileSync, unlinkSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_sheet_mesh_oracle.mjs <app dir>');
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

// ---------------------------------------------------------------- the module, with one capture hook
const src = readFileSync(new URL('sheet-mesh.js', appDir), 'utf8');
const marker = 'export function installSheetMesh(FEATURES, lib) {';
if (!src.includes(marker)) throw new Error('installSheetMesh marker not found');
const hook = marker + `
  if (globalThis.__SM_CAP__) globalThis.__SM_CAP__(() => ({ stateFor, edit, store, allowance, sizeOf, panelAt, straightEdge, arcEdge, newState }));`;
const tmpUrl = new URL('.__sheet_mesh_oracle_probe_' + process.pid + '.mjs', appDir);
writeFileSync(tmpUrl, src.replace(marker, hook));
let SM, cap;
try {
  globalThis.__SM_CAP__ = (f) => { cap = f; };
  SM = await import(tmpUrl.href);
  SM.installSheetMesh({}, { fail: (m) => { throw new Error(m); }, sketchOf() {}, bodyFaces() {}, pointOf() {} });
} finally {
  delete globalThis.__SM_CAP__;
  try { unlinkSync(tmpUrl); } catch { /* already gone */ }
}
const IN = cap();
// the module-level helpers that are not exported: captured with the same hook by reading the same names
const src2 = readFileSync(new URL('sheet-mesh.js', appDir), 'utf8');
const tmp2 = new URL('.__sheet_mesh_oracle_probe2_' + process.pid + '.mjs', appDir);
writeFileSync(tmp2, src2 + '\nexport const __moduleHelpers = { flatOf, linOf, rect, signedArea, ccw, areaOfLoop, areaOf, cutSection, sectionPoly, segCount };\n');
let MH;
try { MH = (await import(tmp2.href)).__moduleHelpers; } finally { try { unlinkSync(tmp2); } catch { /* already gone */ } }

const arr = (xs) => xs.map((v) => v);
const R = { RMIN: SM.RMIN };

// ---------------------------------------------------------------- the maps
const P1 = { o: [1, 2, 3], x: [1, 0, 0], y: [0, 1, 0], nB: [0, 0, 1], flat: { fo: [0.5, -1], fx: [1, 0], fy: [0, 1] } };
const P2 = { o: [-2, 0.5, 4], x: [0, 1, 0], y: [0, 0, 1], nB: [1, 0, 0], flat: { fo: [10, 20], fx: [0, -1], fy: [1, 0] } };
out.maps = {
  rmin: R.RMIN,
  minGap: [0.5, 1, 2, 10, 0.01].map((th) => SM.minGap(th)),
  panelLocal: [SM.panelLocal(P1, [2, 4, 5]), SM.panelLocal(P2, [0, 2, 6]), SM.panelLocal(P1, P1.o), SM.panelLocal(P2, [-2, 0.5, 4])],
  panelPoint: [SM.panelPoint(P1, 1.5, -2.5), SM.panelPoint(P1, 1, 2, 3), SM.panelPoint(P2, 2, 3, 4), SM.panelPoint(P2, 0, 0)],
  panelFlat: [SM.panelFlat(P1, 1.5, -2.5), SM.panelFlat(P2, 2, 3), SM.panelFlat(P1, 0, 0)],
  flatOf: [MH.flatOf(P1, [2, 4, 5]), MH.flatOf(P2, [0, 2, 6])],
  linOf: [MH.linOf(P1, [1, 0, 0]), MH.linOf(P1, [0, 1, 0]), MH.linOf(P2, [0, 0, 1]), MH.linOf(P2, [1, 0, 0])],
  secOfStraight: [SM.secOf({ o: [0, 0, 0], e: [1, 0, 0], u: [0, 1, 0], v: [0, 0, 1] }, [3, 4, 5]),
    SM.secOf({ o: [1, -1, 2], e: [0, 0, 1], u: [1, 0, 0], v: [0, -1, 0] }, [5, 2, 9])],
  secOfArc: [
    SM.secOf({ arc: true, o: [0, 0, 0], v: [0, 0, 1], a0: [1, 0, 0], R: 5, sg: 1 }, [5 * Math.cos(0.5), 5 * Math.sin(0.5), 2]),
    SM.secOf({ arc: true, o: [0, 0, 0], v: [0, 0, 1], a0: [1, 0, 0], R: 5, sg: 1 }, [3, 0, 0]),
    SM.secOf({ arc: true, o: [0, 0, 0], v: [0, 0, 1], a0: [1, 0, 0], R: 5, sg: -1 }, [7 * Math.cos(-0.2), 7 * Math.sin(-0.2), -1.5]),
    SM.secOf({ arc: true, o: [1, 2, 3], v: [0, 1, 0], a0: [0, 0, 1], R: 4, sg: 1 }, [1 + 3 * Math.sin(1.1), 2 + 1, 3 + 3 * Math.cos(1.1)]),
  ],
  secDirs: [
    SM.secDirs({ o: [0, 0, 0], e: [1, 0, 0], u: [0, 1, 0], v: [0, 0, 1] }, 1.5),
    SM.secDirs({ arc: true, o: [0, 0, 0], v: [0, 0, 1], a0: [1, 0, 0], R: 5, sg: 1 }, 0.5),
    SM.secDirs({ arc: true, o: [0, 0, 0], v: [0, 0, 1], a0: [1, 0, 0], R: 5, sg: 1 }, 0),
    SM.secDirs({ arc: true, o: [1, 2, 3], v: [0, 1, 0], a0: [0, 0, 1], R: 4, sg: -1 }, 1.1),
  ],
  bendFlat: [
    SM.bendFlat({ fo: [1, 2], fs: [1, 0], fd: [0, 1] }, 3, -4),
    SM.bendFlat({ fo: [1, 2], fs: [0, 1], fd: [-1, 0] }, 0.5, 2.5),
    SM.bendFlat({ arc: true, fc: [0, 0], fa0: [1, 0], fa1: [0, 1], R: 5, sg: -1 }, 0.5, 1.5),
    SM.bendFlat({ arc: true, fc: [10, -2], fa0: [0, 1], fa1: [-1, 0], R: 3, sg: 1 }, 1.2, -0.5),
  ],
  faceARadius: [SM.faceARadius({ r3: 2, aIsV: true }, 1.5), SM.faceARadius({ r3: 2, aIsV: false }, 1.5),
    SM.faceARadius({ r3: 2.4, aIsV: true }, 2), SM.faceARadius({ r3: 0, aIsV: false }, 0.4)],
};

// ---------------------------------------------------------------- the small geometry
const sq = [[0, 0], [10, 0], [10, 10], [0, 10]];
const tri = [[0, 0], [10, 0], [0, 10]];
const cw = [[0, 0], [0, 10], [10, 10], [10, 0]];
const hole = [sq, [[3, 3], [7, 3], [7, 7], [3, 7]]];
out.clip = {
  signedArea: [MH.signedArea(sq), MH.signedArea(cw), MH.signedArea(tri), MH.signedArea([[0, 0], [1, 1]]), MH.signedArea([])],
  ccw: [MH.ccw(sq), MH.ccw(cw), MH.ccw(tri)],
  areaOfLoop: [MH.areaOfLoop(sq), MH.areaOfLoop(cw), MH.areaOfLoop([[0, 0], [1, 1]])],
  areaOf: [MH.areaOf([sq]), MH.areaOf([cw]), MH.areaOf(hole), MH.areaOf([[[3, 3], [7, 3], [7, 7], [3, 7]]]), MH.areaOf(hole.map((l) => [...l].reverse()))],
  clipLoops: [
    SM.clipLoops([sq], 1, 0, 5), SM.clipLoops([sq], 0, 1, 5), SM.clipLoops([sq], 1, 1, 10),
    SM.clipLoops([sq], -1, 0, -2), SM.clipLoops([sq], 1, 0, 20), SM.clipLoops([sq], 1, 0, -5),
    SM.clipLoops([tri, cw], 1, 0, 2), SM.clipLoops([sq, [[3, 3], [7, 3], [7, 7], [3, 7]]], 0, 1, 5),
    SM.clipLoops([sq], 1, -1, 0), SM.clipLoops([], 1, 0, 5),
  ],
  clipKeep: [
    SM.clipKeep([sq], { na: 1, nb: 0, c: 5 }), SM.clipKeep([sq], { na: 0, nb: 1, c: 3 }),
    SM.clipKeep([sq], { na: 1, nb: 0, c: 2, ta: 0, tb: 1, t0: 3, t1: 7, w: 2 }),
    SM.clipKeep([sq], { na: 1, nb: 0, c: 2, ta: 0, tb: 1, t0: 3, t1: 7, w: 0 }),
    SM.clipKeep([sq], { na: 0, nb: 1, c: 4, ta: 1, tb: 0, t0: 2, t1: 6, w: 1.5 }),
    SM.clipKeep([tri], { na: 1, nb: 1, c: 10, ta: 1, tb: -1, t0: 0, t1: 5, w: 2 }),
    SM.clipKeep([sq], { na: 1, nb: 0, c: 0, ta: 0, tb: 1, t0: 0, t1: 10, w: 100 }),
  ],
  nearLoops: [
    SM.nearLoops([sq], [5, 0], 1e-6), SM.nearLoops([sq], [5, 0.001], 0.01), SM.nearLoops([sq], [5, 0.001], 1e-4),
    SM.nearLoops([sq], [5, 5], 1), SM.nearLoops([sq], [10, 10], 1e-9), SM.nearLoops([sq], [-1, 0], 1.5),
    SM.nearLoops([sq, tri], [1, 9], 0.5), SM.nearLoops([], [0, 0], 1),
  ],
  rect: [MH.rect(0, 2, 3, 5), MH.rect(-1, 1, -2, 2)],
};

// ---------------------------------------------------------------- the section polygons
out.sections = {
  segCount: [[0.5, 64], [Math.PI, 64], [2 * Math.PI, 64], [Math.PI, 8], [-1.2, 64], [0, 64], [8 * Math.PI, 120]].map(([t, r]) => MH.segCount(t, r)),
  cutSection: [MH.cutSection(2, 1.5, 1.2, 10, 6, 1), MH.cutSection(2, 1.5, 1.5707963267948966, 0, 4, 0.5), MH.cutSection(0.5, 2, 2.4, 5, 8, 2)],
  sectionPoly: [MH.sectionPoly(2, 1.5, 1.2, 10, 6, 0.002), MH.sectionPoly(2, 1.5, Math.PI / 2, 0, 4, 0.002),
    MH.sectionPoly(0.5, 2, 2.4, 5, 8, 0.001), MH.sectionPoly(2, 1.5, -0.4, 3, 0, 0.002)],
};

// ---------------------------------------------------------------- the state
const feat = (id, type, extra = {}) => ({ id, type, name: id, ...extra });
const fBase = feat('b1', 'sheetbase');
const sheetFeature = { id: 'b1', t: 2, r: 1.5, k: 0.44, table: null };
out.newState = [IN.newState(fBase, 'plate', sheetFeature), IN.newState(fBase, 'bent', { ...sheetFeature, table: { kind: 'k', rows: [] } }),
  IN.newState(fBase, 'converted', { t: 1, r: 0, k: 0 })];

// stateFor: a part with two base flanges and features around them
const mkPart = (features) => ({ features });
const mkCtx = (part, sheetmetal = new Map(), results = new Map()) => ({ part, sheetmetal, results });
const f0 = feat('sk', 'sketch'), b1 = feat('b1', 'sheetbase'), x1 = feat('x1', 'extrude'), fl1 = feat('fl1', 'sheetflange');
const b2 = feat('b2', 'sheetbase'), fl2 = feat('fl2', 'sheetflange');
const part1 = mkPart([f0, b1, x1, fl1, b2, fl2]);
const st1 = { ...IN.newState(b1, 'plate', sheetFeature), baseId: 'b1' };
const stOther = { ...IN.newState(b2, 'plate', sheetFeature), baseId: 'b2' };
const stAbs = { ...IN.newState(b2, 'plate', sheetFeature), baseId: 'zz', absorbed: ['b1', 'b2'] };
const ctxA = mkCtx(part1, new Map([['b1', st1], ['fl1', st1], ['b2', stOther], ['fl2', stAbs]]), new Map([['b1', { status: 'ok' }], ['fl1', { status: 'ok' }], ['b2', { status: 'ok' }], ['fl2', { status: 'ok' }]]));
const ctxErr = mkCtx(part1, new Map([['b1', st1], ['fl1', st1]]), new Map([['b1', { status: 'error' }], ['fl1', { status: 'ok' }]]));
const ctxNoSt = mkCtx(part1, new Map([['b2', stOther]]), new Map([['b1', { status: 'ok' }], ['b2', { status: 'ok' }], ['fl2', { status: 'ok' }]]));
const ctxSupp = mkCtx(mkPart([feat('b1', 'sheetbase', { suppressed: true }), fl1]), new Map([['b1', st1]]), new Map([['b1', { status: 'ok' }]]));
const ctxEmptyBase = mkCtx(mkPart([feat('b1', 'sheetbase', { suppressed: true }) , feat('fl1', 'sheetflange')]), new Map([['b1', st1], ['fl1', st1]]), new Map([['b1', { status: 'ok' }], ['fl1', { status: 'ok' }]]));
out.stateFor = [
  try_(() => IN.stateFor(ctxA, fl1)), try_(() => IN.stateFor(ctxA, fl2)), try_(() => IN.stateFor(ctxA, b2)),
  try_(() => IN.stateFor(ctxA, f0)), try_(() => IN.stateFor(ctxErr, fl1)), try_(() => IN.stateFor(ctxErr, b1)),
  try_(() => IN.stateFor(ctxNoSt, fl1)), try_(() => IN.stateFor(ctxNoSt, fl2)),
  try_(() => IN.stateFor(ctxSupp, fl1)), try_(() => IN.stateFor(ctxEmptyBase, fl1)),
  try_(() => IN.stateFor(ctxA, feat('nope', 'sheetflange'))),
];

// edit: copies, add ids, note dedupe
const stE = { baseId: 'b1', kind: 'plate', t: 2, r: 1.5, k: 0.44, table: null, pieces: [{ id: 'b1:0', k: 'panel' }], flanges: {}, notes: ['x'] };
const fE = { id: 'fl9', type: 'sheetflange', name: 'F' };
const e1 = IN.edit(stE, fE);
const pc0 = e1.add({ k: 'panel', o: [0, 0, 0] });
const pc1 = e1.add({ k: 'bend', r: 2, id: 'kept' });
e1.note('curved'); e1.note('curved'); e1.note('x'); e1.note('straight');
const e2 = IN.edit(stE, { id: 'z', type: 'sheetflange' });
e2.add({ k: 'panel' }); e2.add({ k: 'panel' });
out.edit = {
  keys: Object.keys(e1), st: { baseId: e1.baseId, kind: e1.kind, t: e1.t, r: e1.r, k: e1.k, table: e1.table },
  pieces: e1.pieces, flanges: e1.flanges, notes: e1.notes, pc0, pc1,
  other: { pieces: e2.pieces, notes: e2.notes }, orig: stE,
};

// store: the plain state in the map, warnings joined once
const ctxS = mkCtx(part1);
const stS = IN.edit(stE, fE); stS.add({ k: 'panel' }); stS.note('n1');
out.store = [
  IN.store(ctxS, fE, stS), ctxS.sheetmetal.get('fl9'), Object.keys(ctxS.sheetmetal.get('fl9')),
  IN.store(ctxS, fE, stS, ['a', 'b', 'a']),
  IN.store(ctxS, { id: 'q', type: 'sheetflange' }, stS, ['x']),
  IN.store(ctxS, { id: 'r', type: 'sheetflange' }, stS, []),
];

// allowance: k factor, own k, own ba, a table hit, a table row missing
const stK = { t: 2, r: 1.5, k: 0.44, table: null };
const stTbl = { t: 2, r: 1.5, k: 0.44, table: { kind: 'allowance', rows: [[2, 1.5, 90, 3.5], [2, 1.5, 45, 1.8], [2, 1.5, 135, 5.1], [3, 1.5, 90, 4.9]] } };
const stDed = { t: 2, r: 1.5, k: 0.44, table: { kind: 'deduction', rows: [[2, 1.5, 90, 2.2], [2, 1.5, 60, 1.1]] } };
const stKk = { t: 2, r: 1.5, k: 0.44, table: { kind: 'k', rows: [[2, 1.5, 90, 0.5]] } };
const stKno = { t: 2, r: 1.5, k: 0.44, table: { kind: 'k', rows: [[2, 1.5, 10, 0.5]] } };
const al = (st, theta, r, own) => { const w = []; const b = try_(() => IN.allowance(st, theta, r, w, own)); return { b, w }; };
out.allowance = [
  al(stK, Math.PI / 2, 1.5), al(stK, Math.PI, 1.5), al(stK, 0.4, 0.4),
  al(stK, Math.PI / 2, 1.5, { k: 0.5 }), al(stK, Math.PI / 2, 1.5, { ba: 2.4 }),
  al(stK, Math.PI / 2, 1.5, { k: null }), al(stK, Math.PI / 2, 1.5, undefined),
  al(stTbl, Math.PI / 2, 1.5), al(stTbl, 45 * Math.PI / 180, 1.5), al(stTbl, 100 * Math.PI / 180, 1.5),
  al(stTbl, 0.1, 1.5), al(stTbl, 150 * Math.PI / 180, 1.5),
  al(stDed, Math.PI / 2, 1.5), al(stDed, 60 * Math.PI / 180, 1.5), al(stDed, Math.PI, 1.5),
  al(stKk, Math.PI / 2, 1.5), al(stKno, Math.PI / 2, 1.5),
  al({ t: 1.25, r: 0.5, k: 0.33, table: { kind: 'allowance', rows: [] } }, 1.2345, 0.75),
];

// ---------------------------------------------------------------- the edges
const panelP = (extra = {}) => ({ k: 'panel', id: 'p0', feat: 'b1', o: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], nB: [0, 0, 1], aUp: true,
  region: [[[0, 0], [100, 0], [100, 50], [0, 50]]], flat: { fo: [0, 0], fx: [1, 0], fy: [0, 1] }, ...extra });
const mkSt = (pieces) => ({ baseId: 'b1', kind: 'plate', t: 2, r: 1.5, k: 0.44, table: null, pieces, flanges: {}, notes: [] });
const P = panelP();
const bendy = { k: 'bend', id: 'b1:1', parent: 'p0', o: [0, 0, 0], nB: [0, 0, 1], region: [[[0, 0], [200, 0], [200, 200], [0, 200]]] };
const stEdges = mkSt([bendy, P]);
out.sizeOf = [
  IN.sizeOf(stEdges), IN.sizeOf(mkSt([])),
  IN.sizeOf(mkSt([panelP({ region: [[[0, 0], [0.3, 0], [0.3, 0.4], [0, 0.4]]] })])),
  IN.sizeOf(mkSt([panelP({ region: [[[0, 0], [1000, 0], [1000, 1000], [0, 1000]]] })])),
  IN.sizeOf(mkSt([panelP({ region: [] })])),
  IN.sizeOf(mkSt([panelP({ region: [[[10, 10], [20, 10], [20, 20], [10, 20]]] })])),
];

// panelAt: A–B on face A (z = 0, v = -nB) or face B (z = t, v = +nB), u out of the material
const PA = (st, A, B, v, u) => try_(() => { const r = IN.panelAt(st, A, B, v, u); return r ? { id: r.id } : null; });
const pn = (extra) => ({ id: 'p' + (extra?.tag ?? 0), ...panelP(extra) });
out.panelAt = [
  PA(stEdges, [20, 0, 0], [80, 0, 0], [0, 0, -1], [0, -1, 0]),
  PA(stEdges, [20, 0, 2], [80, 0, 2], [0, 0, 1], [0, -1, 0]),
  PA(stEdges, [20, 0, 1], [80, 0, 1], [0, 0, -1], [0, -1, 0]),
  PA(stEdges, [20, 10, 0], [80, 10, 0], [0, 0, -1], [0, -1, 0]),
  PA(stEdges, [20, 0, 0], [80, 0, 0], [0, 0, 1], [0, -1, 0]),
  PA(stEdges, [20, 0, 0], [80, 0, 0], [0, 0, -1], [0, 1, 0]),
  PA(stEdges, [20, 50, 0], [80, 50, 0], [0, 0, -1], [0, 1, 0]),
  PA(stEdges, [20, 0, 0], [80, 0, 0], [1, 0, 0], [0, -1, 0]),
  PA(mkSt([pn({ o: [5, 5, 5], nB: [0, 0, 1] })]), [20, 5, 5], [80, 5, 5], [0, 0, -1], [0, -1, 0]),
  PA(mkSt([pn({ o: [0, 0, 2], nB: [0, 0, -1] })]), [20, 0, 2], [80, 0, 2], [0, 0, 1], [0, -1, 0]),
  PA(mkSt([pn({ nB: [0, 0, -1] })]), [20, 0, 0], [80, 0, 0], [0, 0, 1], [0, -1, 0]),
  PA(mkSt([pn({ t: 2 }), pn({ o: [0, 0, 10], tag: 1 })]), [20, 0, 10], [80, 0, 10], [0, 0, -1], [0, -1, 0]),
];

// straightEdge: two plane faces meeting at an edge, flip onto the other face, and failures
const stT = mkSt([P]);
const faceF = (name, o, n) => ({ name, type: 'plane', o, n });
const Bfaces = [faceF('fA', [0, 0, 0], [0, 0, -1]), faceF('fB', [0, 0, 2], [0, 0, 1]), faceF('s0', [0, 0, 0], [0, -1, 0]),
  faceF('s1', [0, 50, 0], [0, 1, 0]), faceF('sx', [0, 0, 0], [1, 0, 0]), faceF('sl', [0, 0, 0], [0, 0, 1]),
  { name: 'cyl', type: 'cylinder', o: [0, 0, 0], n: [0, 0, 1] }];
const erEdge = (faces, a, b, at = null) => ({ faces, a, b, at: at || [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2] });
const B1 = { faces: Bfaces, edges: [] };
const SE = (st, B, er, flip) => try_(() => IN.straightEdge(ctxS, st, B, er, flip));
const short = (r) => (r && r.panel ? { ...r, panel: { id: r.panel.id } } : r);
out.straightEdge = [
  short(SE(stT, B1, erEdge(['fA', 's0'], [20, 0, 0], [80, 0, 0]), false)),
  short(SE(stT, B1, erEdge(['fA', 's0'], [20, 0, 0], [80, 0, 0]), true)),
  short(SE(stT, B1, erEdge(['fB', 's0'], [20, 0, 2], [80, 0, 2]), false)),
  short(SE(stT, B1, erEdge(['fB', 's0'], [20, 0, 2], [80, 0, 2]), true)),
  short(SE(stT, B1, erEdge(['s0', 'sx'], [0, 10, 0], [0, 40, 0]), false)),
  short(SE(stT, B1, erEdge(['fA', 's1'], [20, 50, 0], [80, 50, 0]), false)),
  short(SE(stT, B1, erEdge(['fA', 'sl'], [20, 0, 0], [80, 0, 0]), false)),
  short(SE(stT, B1, erEdge(['fA', 's0'], [20, 0, 0], [80, 0, 1]), false)),
  short(SE(stT, B1, erEdge(['fA', 'cyl'], [20, 0, 0], [80, 0, 0]), false)),
  short(SE(stT, B1, erEdge(['nope', 's0'], [20, 0, 0], [80, 0, 0]), false)),
  short(SE(stT, { faces: Bfaces.filter((f) => f.name !== 's0'), edges: [] }, erEdge(['fA', 's0'], [20, 0, 0], [80, 0, 0]), false)),
  short(SE(stT, B1, erEdge(['fA', 's0'], [20, 5, 0], [80, 5, 0]), false)),
  short(SE(mkSt([panelP({ nB: [0, 0, -1], o: [0, 0, 2] })]), B1, erEdge(['fA', 's0'], [20, 0, 0], [80, 0, 0]), false)),
];

// arcEdge: a circular edge of a panel with a round hole; closed and partial, flip, failures
const ring = (r, n) => Array.from({ length: n }, (_, i) => { const a = 2 * Math.PI * i / n; return [r * Math.cos(a), r * Math.sin(a)]; });
const roundP = (extra = {}) => ({ k: 'panel', id: 'rp', feat: 'b1', o: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], nB: [0, 0, 1], aUp: true,
  region: [[[-30, -30], [30, -30], [30, 30], [-30, 30]], ring(10, 48).reverse()], flat: { fo: [0, 0], fx: [1, 0], fy: [0, 1] }, ...extra });
const stRound = mkSt([roundP()]);
const circ = (c, n, r) => ({ c, n, r });
const erArc = (c, n, r, a, b, at = null) => ({ faces: ['rp'], a, b, circ: circ(c, n, r), at: at || a });
const AE = (st, er, flip) => try_(() => { const r = IN.arcEdge(ctxS, st, { faces: [], edges: [] }, er, flip); return r.panel ? { ...r, panel: { id: r.panel.id } } : r; });
const C0 = [0, 0, 0], N0 = [0, 0, 1];
const ptOn = (r, a) => [r * Math.cos(a), r * Math.sin(a), 0];
out.arcEdge = [
  AE(stRound, erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 0), ptOn(10, 0.3)), false),
  AE(stRound, erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1.0), ptOn(10, 0.3)), false),
  AE(stRound, erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1.0), ptOn(10, 0.3)), true),
  AE(stRound, erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 4.0), ptOn(10, 0.3)), false),
  AE(stRound, erArc([1, 2, 0], N0, 10, [1 + 10 * Math.cos(0), 2 + 10 * Math.sin(0), 0], [1 + 10 * Math.cos(1), 2 + 10 * Math.sin(1), 0], [1 + 10 * Math.cos(0.3), 2 + 10 * Math.sin(0.3), 0]), false),
  AE(stRound, erArc(C0, N0, 5, ptOn(5, 0), ptOn(5, 1), ptOn(5, 0.3)), false),
  AE(stRound, erArc(C0, N0, 15, [15, 0, 0], [15 * Math.cos(1), 15 * Math.sin(1), 0], [15 * Math.cos(0.3), 15 * Math.sin(0.3), 0]), false),
  AE(stRound, erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1), ptOn(10, 0.3)), false),
  AE(mkSt([roundP({ nB: [0, 0, -1], o: [0, 0, 2] })]), erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1), ptOn(10, 0.3)), false),
  AE(mkSt([roundP({ region: [[[-30, -30], [30, -30], [30, 30], [-30, 30]]] })]), erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1), ptOn(10, 0.3)), false),
  AE(mkSt([roundP({ region: [[[-30, -30], [30, -30], [30, 30], [-30, 30]], ring(10, 48)] })]), erArc(C0, N0, 10, ptOn(10, 0), ptOn(10, 1), ptOn(10, 0.3)), true),
  AE(stRound, erArc([0, 0, 2], N0, 10, ptOn(10, 0), ptOn(10, 1), ptOn(10, 0.3)), false),
];

if (process.env.SHEET_MESH_JSON) console.log(JSON.stringify(out));
for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
