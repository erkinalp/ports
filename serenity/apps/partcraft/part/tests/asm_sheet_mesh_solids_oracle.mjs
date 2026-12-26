// The Node oracle for slice 2/5 of sheet-mesh.js (the solid builders and pickedEdge, with lineage.js lineScore /
// edgeScore / edgeLines and brep.js findEdge / describeName): prints the FNV-1a 64 hash of each group the Rust test
// `tests/sheet_mesh_solids_oracle.rs` compares.
//   node tests/asm_sheet_mesh_solids_oracle.mjs <app dir> <path to manifold-3d/manifold.js>
// The solid builders run on the real manifold-3d 3.5.4 wasm the app uses (the same the Rust cc-manifold is bit-equal
// to); the language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree. The inner
// functions of installSheetMesh are reached by a temporary copy of the module with one capture hook (removed at once);
// describeName (module-level in brep.js) is reached the same way.
import { readFileSync, writeFileSync, unlinkSync } from 'node:fs';
const appArg = process.argv[2];
const manArg = process.argv[3];
if (!appArg || !manArg) {
  console.error('usage: node asm_sheet_mesh_solids_oracle.mjs <app dir> <manifold-3d/manifold.js>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const manUrl = manArg.startsWith('/') ? new URL('file://' + manArg).href : manArg;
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

const wasmMod = (await import(manUrl)).default;
const wasm = await wasmMod();
wasm.setup();

// ---------------------------------------------------------------- sheet-mesh.js, with one capture hook
const src = readFileSync(new URL('sheet-mesh.js', appDir), 'utf8');
const marker = 'export function installSheetMesh(FEATURES, lib) {';
if (!src.includes(marker)) throw new Error('installSheetMesh marker not found');
const names = 'stateFor, edit, store, allowance, sizeOf, panelAt, straightEdge, arcEdge, newState, prism, sweep, miterSolid, attach, outlineLeg, attachArc, relief, offsetRun, needBody, pickedEdge';
const hook = marker + `
  if (globalThis.__SM_CAP__) globalThis.__SM_CAP__(() => () => ({ ${names} }));`;
const tmpUrl = new URL('.__sheet_mesh_solids_probe_' + process.pid + '.mjs', appDir);
writeFileSync(tmpUrl, src.replace(marker, hook));

// brep.js describeName, captured from a temporary copy with one export added
const brepSrc = readFileSync(new URL('brep.js', appDir), 'utf8');
const brepTmp = new URL('.__brep_describe_probe_' + process.pid + '.mjs', appDir);
writeFileSync(brepTmp, brepSrc + '\nexport { describeName as __describeName };\n');

let SM, IN, CAP, DESC, LIN;
try {
  globalThis.__SM_CAP__ = (f) => { CAP = f; };
  SM = await import(tmpUrl.href);
  SM.installSheetMesh({}, {
    fail: (m) => { throw new Error(m); },
    sketchOf() {},
    bodyFaces() {},
    pointOf() {},
    describeName: (part, name) => DESC.__describeName(part, name),
  });
  IN = CAP()();
  DESC = await import(brepTmp.href);
  LIN = await import(new URL('lineage.js', appDir).href);
} finally {
  delete globalThis.__SM_CAP__;
  try { unlinkSync(tmpUrl); } catch { /* already gone */ }
  try { unlinkSync(brepTmp); } catch { /* already gone */ }
}

const ctx = {
  M: wasm,
  T: (x) => x,
  part: { resolution: 64, features: [] },
  sheetmetal: new Map(),
  results: new Map(),
  hasBody: () => false,
  bodyFaces: () => null,
};

const r6 = (x) => +x.toFixed(6);
const sum = (m) => {
  const bb = m.boundingBox();
  return {
    vol: r6(m.volume()),
    area: r6(m.surfaceArea()),
    tri: m.numTri(),
    vert: m.numVert(),
    min: bb.min.map(r6),
    max: bb.max.map(r6),
  };
};

const sheet = { id: 'b1', t: 2, r: 1.5, k: 0.44, table: null };
const panel = {
  k: 'panel', id: 'b1:0', feat: 'b1', o: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], nB: [0, 0, 1], aUp: true,
  region: [[[0, 0], [100, 0], [100, 50], [0, 50]]],
  flat: { fo: [0, 0], fx: [1, 0], fy: [0, 1] },
};

// ---------------------------------------------------------------- lineage.js
const lineCases = [
  [null, 'f1.end/f2.side'], ['f1.end', null], ['f1.end', 'f1.end'], ['f1.end/f2.side', 'f1.end/f2.side/f3.side'],
  ['f1.end/f2.side', 'f1.end/f2.side/f3.side/#2'], ['f1.end/f2.side/f3.side', 'f1.end/f2.side'],
  ['f1.end/f2.side', 'f1.end/f9.side'], ['f1.end/f2.side/#2', 'f1.end/f2.side'],
  ['f1.end/f2.side', 'f1.end/f2.side/#2'], ['f1.end/f2.side/#2', 'f1.end/f2.side/#2'], ['', 'f1.end'],
];
out.lineScore = lineCases.map(([w, h]) => LIN.lineScore(w, h));
const es = (ref, rec) => LIN.edgeScore(ref, rec);
out.edgeScore = [
  es({ faces: ['a', 'b'] }, {}),
  es({ faces: ['a', 'b'], lines: ['a/x', null] }, {}),
  es({ faces: ['a', 'b'], lines: ['a/x', null] }, { lines: ['a/x', null] }),
  es({ faces: ['a', 'b'], lines: ['a/x', null] }, { lines: [null, 'a/x'] }),
  es({ faces: ['a', 'a'], lines: ['a/x', null] }, { lines: [null, 'a/x'] }),
  es({ faces: ['a', 'b'], lines: [null, 'b/y'] }, { lines: ['b/y', null] }),
  es({ faces: ['a', 'a'], lines: ['a/x', 'a/y'] }, { lines: ['a/y', 'a/x'] }),
  es({ faces: ['a', 'b'], lines: ['a/x', 'b/y'] }, { lines: ['a/x', 'b/y'] }),
  es({ faces: ['a', 'b'], lines: ['a/x', 'b/y'] }, { lines: ['a/x/f3/z', 'b/y/f3/z'] }),
];
out.edgeLines = [
  LIN.edgeLines({ name: 'a' }, { name: 'b' }, ['a', 'b']),
  LIN.edgeLines({ name: 'a', line: 'a/x' }, { name: 'b' }, ['a', 'b']),
  LIN.edgeLines({ name: 'b', line: 'b/y' }, { name: 'a', line: 'a/x' }, ['a', 'b']),
  LIN.edgeLines({ name: 'a', line: 'a/z' }, { name: 'a', line: 'a/y' }, ['a', 'a']),
  LIN.edgeLines({ name: 'a', line: 'a/y' }, { name: 'a', line: 'a/z' }, ['a', 'a']),
].map((v) => (v === null ? null : v));

// ---------------------------------------------------------------- prism / sweep
out.prism = [
  sum(IN.prism(ctx, [[0, 0], [10, 0], [10, 6], [0, 6]], [1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 2, 3], -2, 4)),
  sum(IN.prism(ctx, [[0, 0], [4, 0], [2, 3]], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [-5, 1, 2], 1, 3)),
  sum(IN.prism(ctx, [[0, 0], [0, 4], [5, 4], [5, 0]], [1, 0, 0], [0, 0, 1], [0, -1, 0], [2, 3, 4], 0, 5)),
];
out.sweep = [
  try_(() => sum(IN.sweep(ctx, [[0, 0], [4, 0], [4, 2], [0, 2]], 5, (x, y, i) => [x, y * 1.5, i * 2], false))),
  try_(() => sum(IN.sweep(ctx, [[0, 0], [4, 0], [4, 2], [0, 2]], 4, (x, y, i) => [x * 0.5 + i, y, i * 2 - x], true))),
];

// ---------------------------------------------------------------- miterSolid
const miterEdge = { S0: [0, 0, 2], e: [1, 0, 0], u: [0, 1, 0], v: [0, 0, 1], run: 40 };
const miterSizes = { r3: 2, th: 1.5, theta: Math.PI / 2, L: 10, nseg: 8, eps: 0.002, ba: 3.5 };
const miterCase = (edge, sizes, miter) => try_(() => {
  const r = IN.miterSolid(ctx, edge, sizes, miter);
  return { bounds: r.bounds, solid: sum(r.solid) };
});
out.miter = [
  miterCase(miterEdge, miterSizes, [null, null]),
  miterCase(miterEdge, miterSizes, [{ tan: 1, off: 1.5 }, null]),
  miterCase(miterEdge, miterSizes, [{ tan: -1, off: 0 }, { tan: 1, off: 2 }]),
  miterCase(miterEdge, { ...miterSizes, L: 0 }, [{ tan: 0.5, off: -1 }, { tan: -0.5, off: 0.5 }]),
  miterCase({ ...miterEdge, run: 0 }, miterSizes, [null, null]),
];

// ---------------------------------------------------------------- attach
const fAttach = { id: 'f2', type: 'sheetflange', name: 'EdgeFlange1' };
const attachEdge = { panel, S0: [0, 0, 2], e: [1, 0, 0], u: [0, 1, 0], v: [0, 0, 1], run: 100 };
const attachCase = (feat, edge, opts) => try_(() => {
  const st = IN.edit(IN.newState({ id: 'b1' }, 'plate', sheet), feat);
  const warnings = [];
  const r = IN.attach(ctx, feat, st, edge, opts, warnings);
  return {
    bend: r.bend,
    leg: r.leg,
    tip: r.tip,
    ba: r.ba,
    toolOp: r.tool.op,
    toolSurfs: r.tool.surfs,
    toolSolid: sum(r.tool.m),
    legTool: r.legTool ? { op: r.legTool.op, surfs: r.legTool.surfs, solid: sum(r.legTool.m) } : null,
    pieces: st.pieces,
    warnings,
  };
});
const skOutline = {
  entities: [
    { id: 'p1', type: 'point', x: 1, y: 0 }, { id: 'p2', type: 'point', x: 11, y: 0 },
    { id: 'p3', type: 'point', x: 11, y: 6 }, { id: 'p4', type: 'point', x: 1, y: 6 },
    { id: 'pc', type: 'point', x: 5, y: 3 }, { id: 'ps', type: 'point', x: 6, y: 3 },
    { id: 'l1', type: 'line', p1: 'p3', p2: 'p4' },
    { id: 'c1', type: 'circle', c: 'pc', r: 1 },
    { id: 'a1', type: 'arc', c: 'pc', s: 'ps' },
  ],
};
const outline = { sk: skOutline, loops: [[[1, 0], [11, 0], [11, 6], [1, 6]]], curves: [{ id: 'l1' }, { id: 'c1' }, { id: 'a1' }, { id: 'x9' }], x0: 1, height: 6 };
out.attach = [
  attachCase(fAttach, attachEdge, { theta: Math.PI / 2, r: 1.5, L: 10 }),
  attachCase(fAttach, attachEdge, { theta: Math.PI / 2, r: 1.5, L: 0 }),
  attachCase(fAttach, attachEdge, { theta: Math.PI / 3, r: 1.5, L: 7, tag: '2', name: 'EdgeFlange1 2' }),
  attachCase(fAttach, attachEdge, { theta: Math.PI / 2, r: 1.5, L: 8, miter: [{ tan: 1, off: 0.5 }, { tan: 1, off: 0.5 }] }),
  attachCase(fAttach, attachEdge, { theta: Math.PI / 2, r: 1.5, L: 0, outline }),
];

// ---------------------------------------------------------------- attachArc
const arcPanelA = {
  k: 'panel', id: 'b1:0', feat: 'b1', o: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], nB: [0, 0, -1], aUp: true,
  region: [[[0, 0], [60, 0], [60, 40], [0, 40]]],
  flat: { fo: [0, 0], fx: [1, 0], fy: [0, 1] },
};
const arcPanelB = { ...arcPanelA, nB: [0, 0, 1], aUp: false };
const arcEdgeA = { panel: arcPanelA, c: [0, 0, 0], a0: [1, 0, 0], v: [0, 0, 1], R: 20, sg: 1, phi: Math.PI / 2 };
const arcEdgeB = { panel: arcPanelB, c: [1, 2, 0], a0: [0, 1, 0], v: [0, 0, 1], R: 25, sg: -1, phi: 2 * Math.PI };
const arcCase = (feat, edge, theta, r, L) => try_(() => {
  const st = IN.edit(IN.newState({ id: 'b1' }, 'plate', sheet), feat);
  const warnings = [];
  const res = IN.attachArc(ctx, feat, st, edge, { theta, r, L }, warnings);
  return {
    bend: res.bend,
    pieces: st.pieces,
    notes: st.notes,
    warnings,
    toolOp: res.tool.op,
    toolSurfs: res.tool.surfs,
    toolSolid: sum(res.tool.m),
  };
});
out.attachArc = [
  arcCase(fAttach, arcEdgeA, Math.PI / 2, 1.5, 5),
  arcCase(fAttach, arcEdgeA, Math.PI / 3, 1.5, 0),
  arcCase(fAttach, arcEdgeB, Math.PI / 2, 1.5, 2),
  arcCase(fAttach, { ...arcEdgeA, R: 1 }, Math.PI / 2, 1.5, 5),
  arcCase(fAttach, { ...arcEdgeA, R: 1, sg: -1 }, Math.PI / 2, 1.5, 0),
];

// ---------------------------------------------------------------- relief / offsetRun / needBody
const reliefEd = { A: [0, 2, 0], e: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] };
const reliefCase = (s0, s1, r, i) => try_(() => {
  const t = IN.relief(ctx, { id: 'f2' }, { t: 2 }, reliefEd, s0, s1, r, i);
  return t === null ? null : { op: t.op, surfs: t.surfs, solid: sum(t.m) };
});
out.relief = [reliefCase(10, 12, 1.5, 0), reliefCase(0, 0, 1.5, 1), reliefCase(1, 1.0000001, 1.5, 2)];
const runCase = (f, len) => try_(() => IN.offsetRun(f, len));
out.offsetRun = [
  runCase({ offsets: [5, 3] }, 100),
  runCase({ offsets: [5, 3] }, 8),
  runCase({ offsets: [0, 0] }, 0.0001),
  runCase({ offsets: [2.5, 1.25] }, 20.5),
];
out.needBody = try_(() => IN.needBody(ctx));

// ---------------------------------------------------------------- pickedEdge / findEdge / describeName
const mkEdge = (faces, at, extra = {}) => {
  const f = [...faces].sort();
  return { faces: f, key: f.join('|'), at, a: [0, 0, 0], b: [1, 0, 0], len: 1, type: 'line', ...extra };
};
const pEdges = [
  mkEdge(['f1.end', 'f2.end'], [10, 0, 0]),
  mkEdge(['f1.end', 'f2.end'], [20, 0, 0]),
  mkEdge(['f1.end', 'f2.side:l1'], [5, 0, 0]),
  mkEdge(['f1.end', 'f3.end'], [30, 0, 0], { alt: ['f1.end|f2.end'] }),
  mkEdge(['f1.end', 'f2.end'], [15, 0, 0], { lines: ['f1.end/f2.end', null] }),
];
const pPart = { resolution: 64, features: [{ id: 'f1', type: 'sheetbase', name: 'BaseFlange' }, { id: 'f2', type: 'sheetflange', name: 'EdgeFlange1' }] };
const pCtx = { ...ctx, part: pPart, hasBody: () => true, bodyFaces: () => ({ edges: pEdges }) };
const pick = (ref) => try_(() => IN.pickedEdge(pCtx, { edges: pEdges }, ref));
out.pickedEdge = [
  pick(null),
  pick({ faces: ['f2.end', 'f1.end'], at: [0, 0, 0] }),
  pick({ faces: ['f2.end', 'f1.end'], at: [19, 0, 0] }),
  pick({ faces: ['f2.end', 'f1.end'], at: [0, 0, 0], lines: ['f1.end/f2.end', null] }),
  pick({ faces: ['f1.end', 'f2.end'], at: [0, 0, 0], lines: [null, 'f1.end/f2.end'] }),
  pick({ faces: ['f1.end', 'f2.end'], at: [15, 0, 0], lines: ['f1.end/f2.end', null] }),
  pick({ faces: ['f1.end', 'f2.side:l1'], at: [0, 0, 0] }),
  pick({ faces: ['f1.end', 'f9.end'], at: [0, 0, 0] }),
  pick({ faces: ['f1.end', 'f0.end'], at: [0, 0, 0] }),
];
out.describeName = [
  DESC.__describeName(pPart, 'f1.end'),
  DESC.__describeName(pPart, 'f2.side:l1'),
  DESC.__describeName(pPart, 'f0.end'),
  DESC.__describeName(pPart, 'garbage'),
  DESC.__describeName(pPart, 'f1.end/f2.side'),
];

if (process.env.PRINT_JSON) console.error(JSON.stringify(out, null, 1));
for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
