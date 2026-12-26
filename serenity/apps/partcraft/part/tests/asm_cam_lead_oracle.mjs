// The Node oracle for cam-offset.js's prim core, cam-lead.js, cam-tabs.js and the side/pin helpers of cam.js
// (slice PAR-005): prints the FNV-1a 64 hash of each group the Rust test `cam_lead` (tests/cam_lead_oracle.rs)
// compares.
//   node tests/asm_cam_lead_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_lead_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const O = await import(new URL('cam-offset.js', appDir).href);
const LEAD = await import(new URL('cam-lead.js', appDir).href);
const TABS = await import(new URL('cam-tabs.js', appDir).href);
const C = await import(new URL('cam.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e.message }; } };

// ---------------------------------------------------------------- prim core (cam-offset.js)
const L1 = O.line([0, 14], [10, 25]);
const A1 = O.arc([0, 0], 5, 0.3, 1.2);
const A2 = O.arc([0, 0], 5, 0.3, 1.2, [5 * Math.cos(0.3), 5 * Math.sin(0.3)], [5 * Math.cos(1.5), 5 * Math.sin(1.5)]);
const C1 = O.circle([2, -1], 3.5, true, 0.7);
const C2 = O.circle([2, -1], 3.5, false, 0);
const prims = () => [L1, A2, C1, C2];
out.prims = {
  ctor: [L1, A1, A2, C1, C2, O.circle([1, 2], 4)],
  len: prims().map((p) => O.lengthOf(p)),
  at: prims().map((p) => [-1, 0, 0.25, 0.5, 1, 1.5, 0.999].map((t) => O.pointAt(p, t))),
  tan: [L1, A2, C2].map((p) => [0, 0.25, 0.5, 1].map((t) => O.tangentAt(p, t))),
  rev: prims().map((p) => O.reversePrim(p)),
  revLoop: O.reverseLoop([L1, A2]),
  loopLen: O.loopLength([L1, A2, C1]),
  sub: [O.subPrim(L1, 0.2, 0.7), O.subPrim(A2, 0.1, 0.6), O.subPrim(A2, 0, 1, [0, 1], [2, 3])],
  arcParam: [[A2, 0.3], [A2, 1.5], [A2, 0], [A2, 5.0], [A2, -1], [A1, -0.9], [A1, 1.2], [C2, 0], [C2, 2 * Math.PI], [C2, 2 * Math.PI + 0.5], [C2, -0.5]].map(([p, a]) => O.arcParam(p, a)),
  arcParamEps: [[A2, 0.3, 1e-12], [A2, 5.0, 1e-12], [C1, 0.7, 1e-12], [A2, 1.5 + 5e-10, 1e-9], [A2, 1.5 + 5e-10, 1e-12]].map(([p, a, e]) => O.arcParam(p, a, e)),
  dist: [[[3, 4], L1], [[3, 4], A1], [[3, 4], A2], [[0, 0], C1], [[0, -5], A2], [[-7, 9], L1], [[0, 1], C1], [[20, 20], C2]].map(([q, p]) => O.distToPrim(q, p)),
  closest: [[[3, 4], L1], [[3, 4], A1], [[3, 4], A2], [[0, 0], C1], [[0, -5], A2], [[-7, 9], L1], [[0, 1], C1]].map(([q, p]) => O.closestOnPrim(q, p)),
  split: O.splitAtLengths([L1, A2], [0, 2, 2, 5, 100, O.loopLength([L1, A2])]),
  splitNone: O.splitAtLengths([L1, A2], []),
  splitCircle: O.splitAtLengths([C1], [O.lengthOf(C1) / 3, (2 * O.lengthOf(C1)) / 3]),
  splitEdge: O.splitAtLengths([O.line([0, 0], [10, 0])], [0.000005, 3, 6.999995, 10 - 0.000005]),
};

// ---------------------------------------------------------------- lead (cam-lead.js)
const P = [2, 3], T = [Math.cos(0.6), Math.sin(0.6)];
const clears = {
  all: () => true,
  none: () => false,
  a: (prim) => (prim.k === 'L' ? prim.e[0] >= prim.s[0] : prim.sw > 0),
  b: (prim) => (prim.k === 'L' ? prim.s[1] < prim.e[1] : prim.r < 3),
};
const leadCases = (clear) => {
  const res = [];
  for (const end of ['in', 'out']) for (const kind of LEAD.LEAD_KINDS) for (const size of [0, 0.005, 4, 8]) for (const sides of [[1], [-1], [1, -1], [], [-1, 1]]) {
    res.push(LEAD.leadPrim(end, kind, P, T, size, sides, clear));
  }
  return res;
};
const leadClearCases = (prim, opts) => LEAD.leadClear(prim, opts);
const wallLin = (q) => 3 - q[1];
const wallRect = (q) => {
  const dx = Math.max(-5 - q[0], q[0] - 5), dy = Math.max(-5 - q[1], q[1] - 5);
  return Math.max(dx, dy);
};
const heightRect = (x, y) => (x >= 0 && x <= 10 && y >= 0 && y <= 10 ? 5 : -Infinity);
const heightDisc = (x, y) => (x * x + y * y <= 25 ? 5 : -Infinity);
const leadPrims = [O.line([0, 0], [8, 0]), O.arc([0, 0], 5, 0, 1.2), O.line([8, 0], [8, 4]), O.arc([4, 4], 2, 0, Math.PI / 2), O.circle([4, 4], 3, true, 0), O.line([0, 0], [0.01, 0])];
out.lead = {
  consts: [LEAD.LEAD_KINDS, LEAD.LEAD_LENGTH],
  newLead: [{}, { leadIn: 'arc' }, { leadOut: 'none' }, { startAt: [[0, 0.5]] }, { startAt: [] }, { leadIn: '' }].map((p) => LEAD.newLead(p)),
  prim: Object.fromEntries(Object.entries(clears).map(([k, c]) => [k, leadCases(c)])),
  clear: [
    ...leadPrims.flatMap((prim) => [
      leadClearCases(prim, { wall: wallLin, min: 0, height: heightRect, R: 6, floor: 5 }),
      leadClearCases(prim, { wall: wallLin, min: 2, height: heightRect, R: 6, floor: 5 }),
      leadClearCases(prim, { wall: wallLin, min: 2.5, height: heightRect, R: 6, floor: 4.9 }),
      leadClearCases(prim, { wall: wallRect, min: 0, height: heightDisc, R: 3, floor: 5, tol: 0.05 }),
      leadClearCases(prim, { wall: wallRect, min: -1, height: heightDisc, R: 1.5, floor: 5 }),
      leadClearCases(prim, { wall: wallRect, min: 0, height: heightRect, R: 0.5, floor: 5 }),
    ]),
    leadClearCases(O.line([0, 6], [10, 6]), { wall: wallLin, min: 1, height: () => -Infinity, R: 10, floor: 0 }),
    leadClearCases(O.line([0, 0], [10, 0]), { wall: wallRect, min: 0, height: heightRect, R: 20, floor: 4, tol: 0.01 }),
    leadClearCases(O.arc([0, 0], 5, 0, Math.PI), { wall: wallLin, min: -1, height: heightDisc, R: 2, floor: 5 }),
  ],
  heights: [[0, 0], [5, 5], [10, 10], [10.1, 5], [0.1, 9.9], [-0.01, 0]].map(([x, y]) => {
    const h = x < 5 ? heightRect : heightDisc;
    return [x, y, [0, 1.5, 3, 6, 10].map((R) => LEAD.heightUnder(h, [x, y], R))];
  }),
};

// ---------------------------------------------------------------- tabs (cam-tabs.js)
const loopA = [
  O.line([0, 0], [10, 0]), O.arc([10, 2], 2, -Math.PI / 2, Math.PI / 2), O.line([12, 2], [12, 8]),
  O.arc([10, 8], 2, 0, Math.PI / 2), O.line([10, 10], [0, 10]), O.line([0, 10], [0, 0]),
];
const loopB = [O.line([0, 0], [4, 0]), O.arc([4, 2], 2, -Math.PI / 2, Math.PI), O.line([6, 4], [0, 4]), O.line([0, 4], [0, 0])];
const loopC = [O.circle([0, 0], 4)];
const loopD = [O.line([0, 0], [10, 0]), O.line([10, 0], [10, 10]), O.line([10, 10], [0, 0])];
const loops = { A: loopA, B: loopB, C: loopC, D: loopD };
const sharePts = [-0.1, 0, 0.1, 0.25, 0.5, 0.75, 0.999, 1, 1.3, 2.5];
const nearPts = [[3, 0], [5, 0.2], [12, 5], [11, 9], [0, 5], [6, 6], [10, 0], [11.9, 1.9], [25, 25]];
const lA = O.loopLength(loopA);
const spansA = TABS.cornerSpans(loopA);
const zonesA = TABS.zonesOf([2, 15, 30], 4, lA);
out.tabs = {
  consts: [O.TAU, O.EPS],
  pointAtShare: Object.fromEntries(Object.entries(loops).map(([k, l]) => [k, sharePts.map((s) => TABS.pointAtShare(l, s))])),
  shareOfPoint: Object.fromEntries(Object.entries(loops).map(([k, l]) => [k, nearPts.map((q) => TABS.shareOfPoint(l, q))])),
  arcOf: Object.fromEntries(Object.entries(loops).map(([k, l]) => [k, nearPts.map((q) => TABS.arcOf(l, q))])),
  corners: Object.fromEntries(Object.entries(loops).map(([k, l]) => [k, [undefined, 0, 30, 60, 90, 179].map((d) => TABS.cornerSpans(l, d))])),
  checkShare: [
    [lA, spansA, 0.5, 4, []], [lA, spansA, 0.5, 4, [0.52]], [lA, spansA, 0.5, 4, [0.9]], [lA, spansA, 0.25, 2, []],
    [lA, spansA, 0.0, 2, []], [lA, spansA, 0.97, 3, []], [lA, spansA, 0.5, lA, []], [lA, spansA, 0.5, lA + 1, []],
    [0, [], 0.5, 1, []], [lA, spansA, -0.25, 2, [0.5]], [lA, spansA, 1.5, 2, [0.489]], [lA, spansA, 0.5, 0.001, [0.5]],
  ].map(([L, sp, s, w, others]) => TABS.checkShare(L, sp, s, w, others)),
  checkTab: [
    [loopA, 0.5, 4, []], [loopA, 0.5, 4, [0.52]], [loopA, 0.25, 10, []], [loopA, 0.25, 100, []], [loopC, 0.5, 4, []],
    [loopD, 0.5, 2, []], [loopD, 0.999, 2, []],
  ].map(([l, s, w, others]) => TABS.checkTab(l, s, w, others)),
  zones: [
    TABS.zonesOf([1, 5, 12.5], 3, 20), TABS.zonesOf([0, 20], 2, 20), TABS.zonesOf([], 2, 10), TABS.zonesOf([2, 1, 2], 1, 10),
    TABS.zonesOf([19.5, 0.5, 10], 2, 20),
  ],
  pieces: [
    TABS.tabPieces(loopA, zonesA), TABS.tabPieces(loopA, []), TABS.tabPieces(loopC, TABS.zonesOf([1, 20], 4, O.loopLength(loopC))),
    TABS.tabPieces(loopA, TABS.zonesOf([0, lA], 4, lA)),
  ],
};

// ---------------------------------------------------------------- sides and pins (cam.js)
const heights = {
  rect: (x, y) => (x >= -5 && x <= 5 && y >= -3 && y <= 3 ? 4 : -Infinity),
  circ: (x, y) => (x * x + (y - 1) * (y - 1) <= 9 ? 2.5 : -Infinity),
  none: () => -Infinity,
};
const mkModel = (kind, extra = {}) => ({
  box: { min: [-5, -3, 0], max: [5, 3, 8] },
  stock0: { kind: 'box', min: [-8, -6, -1], max: [8, 6, 9], c: null, r: null },
  heightAt: heights[kind],
  ...extra,
});
const mR = mkModel('rect'), mC = mkModel('circ'), mN = mkModel('none');
const sideDefs = [
  { about: 'x', split: null, overlap: 0.5 },
  { about: 'x', split: 2, overlap: 0 },
  { about: 'y', split: 3.5, overlap: 1 },
  { about: 'y', overlap: 0.25 },
  { about: 'x', split: 100, overlap: 2 },
];
const pinSets = [[], [[0, 0]], [[0, 2], [0, -2]], [[0, 2]], [[3, 2], [3, -2], [0, 0]], [[0, 0.005], [0, -0.005]], [[-7, 5], [-7, -5]], [[1, 1]]];
out.sides = {
  limits: sideDefs.map((s) => [C.sideLimits(mR, s), C.sideLimits(mC, s), C.sideLimits(mN, s)]),
  limitsBox: [
    { box: { min: [0, 0, -2], max: [10, 20, 6] }, stock0: { min: [-1, -1, -5], max: [11, 21, 7] } },
    { box: { min: [100, 100, 100], max: [100, 100, 100] }, stock0: { min: [0, 0, 0], max: [0, 0, 0] } },
  ].map((m) => [C.sideLimits(m, { about: 'x', split: 1, overlap: 0.5 }), C.sideLimits(m, { about: 'y', overlap: 1 })]),
  turn: sideDefs.map((s) => C.turnLine(mR, s)),
  turn2: [
    { box: { min: [-5, -3, 0], max: [5, 3, 8] }, stock0: { min: [-8, -6, -1], max: [8, 10, 9] } },
    { box: { min: [-5, -3, 0], max: [5, 3, 8] }, stock0: { min: [-8, 1, -1], max: [14, 6, 9] } },
  ].flatMap((m) => [{ about: 'x', overlap: 0.5 }, { about: 'y', overlap: 0.5 }].map((s) => C.turnLine(m, s))),
  pinDia: [
    [{ pinDia: 5 }, { d: 8 }], [{}, { d: 8 }], [{ pinDia: null }, { d: 8 }], [{}, null], [{}, { d: 0.5 }], [{ pinDia: 2.5 }, null], [{ pinDia: '5' }, { d: 8 }],
  ].map(([s, t]) => C.pinDiaOf(s, t)),
  propose: sideDefs.slice(0, 4).flatMap((s) => [[0, 0], [3, 6], [10, 6], [0, 20], [1, 2]].map(([toolR, pinD]) => C.proposePins(mR, s, toolR, pinD))),
  propose2: [
    C.proposePins({ box: { min: [-2, -1, 0], max: [2, 1, 5] }, stock0: { min: [-3, -2, 0], max: [3, 2, 5] } }, { about: 'y', overlap: 0.5 }, 0, 0),
    C.proposePins({ box: { min: [0, 0, 0], max: [200, 200, 5] }, stock0: { min: [-10, -10, 0], max: [10, 10, 5] } }, { about: 'x', overlap: 0.5 }, 0, 0),
    C.proposePins({ box: { min: [-100, -100, 0], max: [100, 100, 5] }, stock0: { min: [-10, -10, 0], max: [10, 10, 5] } }, { about: 'y', overlap: 0.5 }, 0, 0),
  ],
  twin: [
    ...[[0, 0], [0, 2], [0, -2], [0, 0.009], [0, 0.01], [0, -0.01], [5, 3]].flatMap((p) => [
      C.pinTwin(mR, { about: 'x', overlap: 0.5 }, p), C.pinTwin(mR, { about: 'y', overlap: 0.5 }, p),
    ]),
    C.pinTwin(mR, sideDefs[2], [1, 3.5]), C.pinTwin(mR, sideDefs[2], [1, 0]), C.pinTwin(mR, sideDefs[2], [1, 10]),
  ],
  problem: [
    ...[[0, 0], [0, 4], [8, 0], [7.5, 0], [7, 0], [-7, 0], [-7, 5], [0, 6], [0, 5.5], [5, 3], [5.5, 3]].flatMap((p) => [
      [0, 6], [2, 6], [0, 2], [3, 2], [0.5, 0.5],
    ].map(([toolR, pinD]) => [C.pinProblem(mR, { about: 'x' }, p, toolR, pinD), C.pinProblem(mC, { about: 'x' }, p, toolR, pinD), C.pinProblem(mN, { about: 'x' }, p, toolR, pinD)])),
  ],
  missing: pinSets.flatMap((pins) => [
    C.pinsMissingTwin(mR, { about: 'x', overlap: 0.5, pins }),
    C.pinsMissingTwin(mR, { about: 'y', overlap: 0.5, pins }),
  ]),
  missingNoPins: [C.pinsMissingTwin(mR, { about: 'x', overlap: 0.5 })],
};

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
