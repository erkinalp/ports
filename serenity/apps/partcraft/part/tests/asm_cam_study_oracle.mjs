// The Node oracle for cam.js's study model (0.16.0) and the leaf CAM modules it needs (slice PAR-003): prints the
// FNV-1a 64 hash of each group the Rust test `cam_study` (tests/cam_study_oracle.rs) compares.
//   node tests/asm_cam_study_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_study_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const C = await import(new URL('cam.js', appDir).href);
const P = await import(new URL('cam-postdef.js', appDir).href);
const FMT = await import(new URL('cam-fmt.js', appDir).href);
const KIN = await import(new URL('cam-kin.js', appDir).href);
const MACH = await import(new URL('cam-machines.js', appDir).href);
const ML = await import(new URL('cam-machlib.js', appDir).href);
const MT = await import(new URL('cam-materials.js', appDir).href);
const PAT = await import(new URL('cam-pattern.js', appDir).href);
const FX = await import(new URL('cam-fixtures.js', appDir).href);
const TABS = await import(new URL('cam-tabs.js', appDir).href);
const LEAD = await import(new URL('cam-lead.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return e && e.line !== undefined ? { error: e.message, line: e.line } : { error: e.message }; } };
const clone = (x) => JSON.parse(JSON.stringify(x));

// ---------------------------------------------------------------- constant tables
out.consts = {
  axes: C.AXES,
  posts: C.POSTS,
  opTypes: C.OP_TYPES,
  opGroups: C.OP_GROUPS,
  canTilt: Object.fromEntries(Object.keys(C.OP_GROUPS).map((k) => [k, C.canTilt(k)])),
  opParams: C.OP_PARAMS,
  holeOrders: C.HOLE_ORDERS,
  outlineSides: C.OUTLINE_SIDES,
  origins: C.ORIGINS,
  originLabels: Object.fromEntries(Object.keys(C.ORIGINS).map((k) => [k, C.originLabel(k)])),
  defaultParams: Object.fromEntries(Object.keys(C.OP_PARAMS).map((k) => [k, C.defaultParams(k)])),
  studyVersion: C.STUDY_VERSION,
  postLimits: C.POST_LIMITS,
  manualLimits: C.MANUAL_LIMITS,
};

// ---------------------------------------------------------------- newSetup / newStudy
out.fresh = { setup: C.newSetup(), study: C.newStudy() };

// ---------------------------------------------------------------- newOp
const opCases = [
  ['face', { id: 'a1' }],
  ['pocket', { id: 'a2', params: { stepdown: 3, reliefs: 'tbone' }, geo: { faces: [{ name: 'f1.side', at: [1, 2, 3] }], edges: [] } }],
  ['manual', { id: 'a3', name: 'my step', lines: 'G0 X1\nM3 S1000\n' }],
  ['manual', { id: 'a4', lines: ['', '  G1 X2  ', null], side: 'b' }],
  ['five', { id: 'a5', orient: { tilt: 30, turn: 45 }, params: { lean: 20 } }],
  ['contour', { id: 'a6', tool: 't1', restOf: 'o1', side: 'b', params: { tabs: 3 } }],
  ['face', { id: 'a7', name: '', tool: '' }],
  ['drill', { id: 'a8', params: { order: 'x' } }],
  ['probe', { id: 'a9', geo: { faces: [], edges: [], extra: true }, params: null }],
].map(([t, p]) => [t, try_(() => C.newOp(t, p))]);
const autoOp = C.newOp('face', { id: '' });
out.newOp = {
  cases: opCases,
  auto: [typeof autoOp.id === 'string' && /^o\d/.test(autoOp.id), { ...autoOp, id: 'AUTO' }],
  bad: try_(() => C.newOp('nope', {})),
};

// ---------------------------------------------------------------- manual lines
const lineInputs = [
  'G0 X1\n\nG1 Y2\n\n', 'a\tb\r\nc\rd\u0001e', Array.from({ length: 50 }, (_, i) => 'L' + i),
  [''.padEnd(130, 'x'), '  x'.repeat(30), 'ab'.repeat(70)], '  trail  \n\t\n', null, 123,
  ['x', null, 5], '\u2028hi\u2029there', 'x'.repeat(130),
];
const moves = ['G0 X1', 'G01 X1', 'G1', 'G10 X1', 'G4 P1', 'M3', 'M30', 'M03', 'S12000', 'T1', 'T +5', 'X1', '(G0 X1)', '; M3',
  'TOOL CALL 1', 'TOOL CALLX', 'L X1', 'CC IX2', 'C IY3', 'LBL 1', 'G0.5', 'MG1', 'GARBAGE', 'G 0', 'M 3', 'T1M3', 'S-5', 'L  X'];
out.manual = {
  lines: lineInputs.map((x) => try_(() => C.cleanManualLines(x))),
  notRead: moves.map((s) => [s, C.manualNotRead([s])]),
  combo: [C.manualNotRead([]), C.manualNotRead(['G1 X1', 'ok']), C.manualNotRead(['ok', 'ok'])],
};

// ---------------------------------------------------------------- readSetup
out.setup = {
  defaults: try_(() => C.readSetup({ axis: '+y', origin: 'stock-top-min' })),
  full: try_(() => C.readSetup({
    axis: '-x', origin: 'model-origin',
    stock: { kind: 'cylinder', mode: 'fixed', side: 5, top: 2, bottom: 1, size: [10, 20, 30], r: 40, margin: 3, thickness: 2 },
    material: 'steel',
    machine: { post: 'fanuc', preset: 'mill3-iso', maxRpm: 12000, rapid: 8000, toolChange: 10, kin: 'a', rotaryIn: 'head', tcp: true, pivot: [1, 2, 3], tiltMax: 90 },
    program: 42, coolant: 'mist', note: ' hello \n\u0001 world ', holdPost: false,
    sides: { about: 'x', split: 3, overlap: 1, pins: [[1, 2], [3, 4]], pinDia: 5, pinDepth: 8, pinTool: 'dr1' },
    pattern: { kind: 'grid', nx: 2, ny: 2, dx: 10, dy: 20 },
    fixtures: [{ id: 'fx1', name: ' V ', kind: 'vise', x: 1, y: 2, z: 3, turn: 0, jawW: 120, jawH: 40, jawT: 20, opening: 60, base: 50 }],
    materialOwn: { name: 'My Al', base: 'aluminum', vc: 210, fzk: 0.006, fzMin: 0.01, fzMax: 0.08, drillVc: 0.5, frk: 0.025, note: 'n' },
  })),
  machineDef: try_(() => C.readSetup({ axis: '+z', origin: 'stock-bottom-centre', machine: { post: 'custom:my', def: { name: 'M', kind: 'router', travel: [1, 2, 3], post: 'grbl' }, at: [1, null, 3] } })),
  nullParts: try_(() => C.readSetup({ axis: '+y', origin: 'model-top-centre', stock: null, machine: null, note: '   ', holdPost: true, material: 'nope' })),
  customNoDef: try_(() => C.readSetup({ axis: '+y', origin: 'model-origin', machine: { post: 'custom:x' }, at: [1, 2, 3] })),
  errs: [
    ['notObj', null], ['array', []], ['axis', { axis: '+q', origin: 'model-origin' }], ['origin', { axis: '+y', origin: 'x' }],
    ['side', { axis: '+y', origin: 'model-origin', stock: { side: -1 } }], ['sizeLen', { axis: '+y', origin: 'model-origin', stock: { size: [1, 2] } }],
    ['sizeVal', { axis: '+y', origin: 'model-origin', stock: { size: [1, 2, 0.01] } }], ['programFrac', { axis: '+y', origin: 'model-origin', program: 1.5 }],
    ['maxRpm', { axis: '+y', origin: 'model-origin', machine: { maxRpm: 50 } }], ['tiltMax', { axis: '+y', origin: 'model-origin', machine: { tiltMax: 200 } }],
    ['postMissingCustom', { axis: '+y', origin: 'model-origin', machine: { post: 'custom:x' } }],
    ['sides', { axis: '+y', origin: 'model-origin', sides: { about: 'z' } }],
    ['pattern', { axis: '+y', origin: 'model-origin', pattern: { kind: 'grid', nx: 0 } }],
    ['fixtures', { axis: '+y', origin: 'model-origin', fixtures: [{}] }],
    ['def', { axis: '+y', origin: 'model-origin', machine: { def: { name: '' } } }],
    ['atBad', { axis: '+y', origin: 'model-origin', machine: { def: { name: 'M' }, at: [1, 'x', 3] } }],
  ].map(([name, j]) => [name, try_(() => C.readSetup(j))]),
};

// ---------------------------------------------------------------- readParams
out.params = [
  ['face', {}], ['face', { clearance: 5, stepover: 0.5, direction: 'y', oneWay: true }],
  ['face', null], ['face', 'x'], ['face', { unknownKey: 1 }],
  ['contour', { leadIn: 'arc', leadOut: 'square', leadInLen: 10, leadOutLen: 2.5, finish: 5, finishFeed: 1000, tabs: 4, tabAt: [[0, 0.5], [1, 0.25]], startAt: [[2, 0.1]] }],
  ['contour', { tabAt: [] }], ['contour', { tabAt: null }], ['contour', { startAt: [[0, 0.1], [0, 0.2]] }], ['contour', { leadIn: 'bad' }],
  ['contour', { tabs: 1.5 }], ['contour', { finish: 0, finishFeed: 0 }],
  ['drill', { order: 'y', chamferDia: 2, dwell: 5, peckReduce: 10, diaMin: 1, diaMax: 3, peckMin: 0.5 }],
  ['drill', { order: 'near', chamferDia: 0 }], ['drill', { order: '' }], ['drill', { dwell: -1 }], ['drill', { order: null }],
  ['pocket', { stepover: 2 }], ['pocket', { entry: 'bad' }], ['pocket', { finish: 1 }],
  ['rotary', { axisY: 3, axisZ: null, xFrom: -2 }], ['manual', { a: 1 }], ['face', { retract: 0, feedHeight: 0.1 }],
].map(([t, p]) => [t, try_(() => C.readParams(t, p))]);

// ---------------------------------------------------------------- readStudy
const base = () => clone(C.newStudy());
const st = base();
st.setup = C.readSetup({ axis: '+x', origin: 'stock-bottom-centre', material: 'brass', machine: { post: 'grbl' }, program: 7, coolant: 'off', note: 'hi' });
st.ops = [
  { id: 'o1', type: 'face', name: 'Face 1', tool: 'em6', geo: { faces: [{ name: 'f1.top', at: [0, 0, 10] }], edges: [] }, params: { stepdown: 3 } },
  { id: 'o2', type: 'contour', tool: null, geo: { faces: [], edges: [{ faces: ['f1.side', '?'], at: [1, 0, 0] }], sides: ['outside', ''], sketch: { id: 'f2', loops: ['s1', 's2', 's1'], side: { s1: 'outside' }, use: { s2: 'detail' }, depth: 2 } }, params: { leadIn: 'arc', tabs: 2, tabAt: [[0, 0.2]] }, orient: null, side: 'b' },
  { id: 'o3', type: 'pocket', tool: 'em3', geo: { faces: [], edges: [], sketch: { id: 'sk', loops: ['a'], depth: null } }, restOf: 'o1' },
  { id: 'o4', type: 'blend', tool: 'bm6', geo: { lines: [{ faces: ['f1.a', 'f1.b'], at: [0, 0, 1], rev: true }] }, orient: { tilt: 20, turn: 30 } },
  { id: 'o5', type: 'manual', name: 'step', lines: 'G0 X0\nM5', side: 'b' },
  { id: 'o6', type: 'probe', tool: 'em6', orient: { tilt: 30 }, suppressed: true },
  { id: 'o7', type: 'five', tool: 'em6', orient: { tilt: 10, turn: 1 } },
  { id: 'o8', type: 'face', tool: 'em6', geo: { faces: [], edges: [], lines: [], sides: ['on'], sketch: { id: 'x', loops: [] } }, orient: { tilt: 0, turn: 5 } },
];
st.posts = [{ id: 'mine', text: 'post mine\non start\nraw hello\nend\n' }];
const customOk = base();
customOk.setup.machine.post = 'custom:mine';
customOk.posts = [{ id: 'mine', text: 'post mine\non start\nraw hello\nend\n' }];
const mkErr = (name, mut) => { const s = base(); mut(s); return [name, try_(() => C.readStudy(s))]; };
const runStudy = (name, raw) => [name, try_(() => C.readStudy(raw))];
const errCases = [
  runStudy('nonObject', null), runStudy('array', []),
  runStudy('versionNewer', { ...base(), version: 2 }), runStudy('versionOld', { ...base(), version: 0 }), runStudy('versionStr', { ...base(), version: '1' }),
  runStudy('toolsBad', { ...base(), tools: {} }), runStudy('toolsMany', { ...base(), tools: Array(201).fill(base().tools[0]) }),
  runStudy('opsBad', { ...base(), ops: {} }), runStudy('opsMany', { ...base(), ops: Array(501).fill({ id: 'x', type: 'face', tool: null }) }),
  mkErr('toolDup', (s) => { s.tools.push(clone(s.tools[0])); }),
  mkErr('toolBad', (s) => { s.tools[0].d = 0; }),
  mkErr('opType', (s) => { s.ops = [{ id: 'a', type: 'nope' }]; }),
  mkErr('opId', (s) => { s.ops = [{ id: 'a b', type: 'face', tool: null }]; }),
  mkErr('opIdDup', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null }, { id: 'a', type: 'face', tool: null }]; }),
  mkErr('opToolMissing', (s) => { s.ops = [{ id: 'a', type: 'face' }]; }),
  mkErr('opToolBad', (s) => { s.ops = [{ id: 'a', type: 'face', tool: 'zz' }]; }),
  mkErr('opGeo', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, geo: { faces: {} } }]; }),
  mkErr('opGeoMany', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, geo: { faces: Array(501).fill({ name: 'f1.a', at: [0, 0, 0] }) } }]; }),
  mkErr('faceRef', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, geo: { faces: [{ name: 'bad', at: [0, 0, 0] }] } }]; }),
  mkErr('faceAt', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, geo: { faces: [{ name: 'f1.a', at: [0, 0, 'x'] }] } }]; }),
  mkErr('edgeRef', (s) => { s.ops = [{ id: 'a', type: 'contour', tool: null, geo: { edges: [{ faces: ['f1.a'], at: [0, 0, 0] }] } }]; }),
  mkErr('sketch', (s) => { s.ops = [{ id: 'a', type: 'pocket', tool: null, geo: { sketch: { id: '', loops: [] } } }]; }),
  mkErr('sidesMany', (s) => { s.ops = [{ id: 'a', type: 'contour', tool: null, geo: { sides: Array(5001).fill('on') } }]; }),
  mkErr('blendLines', (s) => { s.ops = [{ id: 'a', type: 'blend', tool: null, geo: { lines: 'x' } }]; }),
  mkErr('blendLinesNull', (s) => { s.ops = [{ id: 'a', type: 'blend', tool: null, geo: { lines: null } }]; }),
  mkErr('orientRange', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, orient: { tilt: 200, turn: 0 } }]; }),
  mkErr('orientType', (s) => { s.ops = [{ id: 'a', type: 'face', tool: null, orient: 5 }]; }),
  mkErr('manualOk', (s) => { s.ops = [{ id: 'a', type: 'manual', name: '', lines: ['G0 X1', null, ''] }]; }),
  mkErr('postsBadType', (s) => { s.posts = 'x'; }),
  mkErr('postIdBad', (s) => { s.posts = [{ id: 'a b', text: '' }]; }),
  mkErr('postTextBad', (s) => { s.posts = [{ id: 'a', text: 123 }]; }),
  mkErr('postParse', (s) => { s.posts = [{ id: 'a', text: 'post a\nbadline\n' }]; }),
  mkErr('postNoId', (s) => { s.posts = [{ id: 'a', text: '' }]; }),
  mkErr('customMissing', (s) => { s.setup.machine.post = 'custom:zzz'; }),
  mkErr('setupNull', (s) => { s.setup = null; }),
];
out.study = { full: try_(() => C.readStudy(st)), minimal: try_(() => C.readStudy(base())), customOk: try_(() => C.readStudy(customOk)), errs: errCases };

// ---------------------------------------------------------------- parsePost
const postText = `post fanuc
name Fanuc-style control (.nc)
extension NC
line-numbers 10 from 5 bare all
helical-arcs lines
decimal-point yes
canned-cycles no
machine lathe
lathe-x radius
dwell-cycles drill peck
modal motion G0 G1 G2 G3
on start
raw %{name|upper}
comment hello {tool.d}
emit G0 X{x}~ Y{y}~ F100
word Z{z}!
if op.tilt == 0
set modal G1
else
reset G0 G1
end
if moved and not first
do rapid X0 Y0 Z1
else
end
for tool in tools
if yes or no
raw x
end
end
on rapid
emit G1 X{x} Y{y}|dec:2
word Z{z}|sign
emit A{} B{arc.cx|pad:03} C{name|cut:2} D{x??Y}
on end
raw %%
end
`;
const postBase = 'post t\n';
const postErrs = [
  ['empty', ''], ['noId', 'name x\n'], ['badId', 'post a b\n'], ['unknownTop', 'post t\nfoo\n'],
  ['unclosed', 'post t\non start\nraw x\n'], ['elseNoIf', 'post t\non start\nelse\nend\n'],
  ['endTop', 'post t\nend\n'], ['unknownEvent', 'post t\non nope\nend\n'], ['twice', 'post t\non start\nend\non start\nend\n'],
  ['badExpr', 'post t\non start\nif\nend\n'], ['badOperand', 'post t\non start\nset x 1 2\nend\n'], ['badFilter', 'post t\non start\nraw {x|bogus}\nend\n'],
  ['filterArg', 'post t\non start\nraw {x|dec:9}\nend\n'], ['padArg', 'post t\non start\nraw {x|pad:}\nend\n'],
  ['unclosedTpl', 'post t\non start\nraw {x\nend\n'], ['forceAlone', 'post t\non start\nemit X1!\nend\n'],
  ['notGroup', 'post t\non start\nemit G0~\nend\n'], ['unknownVar', 'post t\non start\nraw {tool.zz}\nend\n'],
  ['doErr', 'post t\non start\nif yes\ndo feed X1 Y2 Z3\nend\nend\n'], ['setErr', 'post t\non start\nset\nend\n'],
  ['resetErr', 'post t\non start\nreset\nend\n'], ['forErr', 'post t\non start\nfor x in nope\nend\nend\n'],
  ['dwellErr', 'post t\ndwell-cycles bogus\n'], ['helicalErr', 'post t\nhelical-arcs maybe\n'],
  ['yesNoErr', 'post t\ndecimal-point maybe\n'], ['extErr', 'post t\nextension toolong!\n'], ['lineNumErr', 'post t\nline-numbers abc\n'],
  ['lineNumZero', 'post t\nline-numbers 0\n'], ['machineErr', 'post t\nmachine nope\n'], ['latheXErr', 'post t\nlathe-x nope\n'],
  ['setNoSpace', 'post t\non start\nsetx 1\nend\n'], ['nestedOn', 'post t\non start\non end\nend\n'],
];
out.postdef = {
  full: try_(() => P.parsePost(postText)),
  min: try_(() => P.parsePost('post t\n')),
  variants: ['post t\nextension NC\nline-numbers off\n', 'post t\nline-numbers 20\n', 'post t\nline-numbers 5 from 100\n', 'post t\nmodal motion G0 G1\non start\nemit G0~\nend\n', 'post t\nmodal motion G0 G1\non start\nemit G0~ X1!\nend\n'].map((x) => try_(() => P.parsePost(x))),
  errs: postErrs.map(([n, x]) => [n, try_(() => P.parsePost(x))]),
};

// ---------------------------------------------------------------- leaf modules
out.leaves = {
  fmt: {
    q: [-0.0004, 0.0005, 1.23456, -1.0005, 10, -10, 0].map((v) => [FMT.q(v), FMT.num(v), FMT.num(v, true)]),
    safe: ['a(b)  c', '  hi  ', '⌀10 ° 90', '\u00e9x', 'a\t b', '(x)', 'long '.repeat(30), 'x'.repeat(130), 'a\u2013b\u2014c'].map((s) => FMT.safeComment(s)),
  },
  kin: {
    identity: KIN.IDENTITY,
    tilted: [-0.2, 0, 0.2, 1].map((t) => [KIN.isTilted({ tilt: t, turn: 15 }), KIN.isTilted(null), KIN.isTilted({})]),
    mat: [KIN.orientMatrix(null), KIN.orientMatrix({ tilt: 30, turn: 45 }), KIN.orientMatrix({ tilt: 0, turn: 10 })],
    vec: [KIN.toolVector(null), KIN.toolVector({ tilt: 20, turn: 30 })],
    fromVec: [[0, 0, 1], [0.5, 0.5, 0.7071067811865476], [0, 1, 0], [-1, 0, 0], [0, 0, 0]].map((v) => KIN.orientFromVector(v)),
    keys: [null, { tilt: 0, turn: 30 }, { tilt: 10.5, turn: -30 }, { tilt: 20, turn: 370 }].map((o) => KIN.orientKey(o)),
    mul: [KIN.mulMV(KIN.orientMatrix({ tilt: 30, turn: 45 }), [1, 2, 3]), KIN.mulTV(KIN.orientMatrix({ tilt: 30, turn: 45 }), [1, 2, 3])],
    helpers: [KIN.mulMM(KIN.rotX(0.5), KIN.rotY(-0.2)), KIN.mulMM(KIN.rotZ(1), KIN.transpose(KIN.rotX(0.3))), KIN.rotX(-0.1), KIN.rotY(0.2), KIN.rotZ(0.3)],
  },
  machines: {
    byId: ['mill-generic', 'lathe-iso', 'nope', null].map((id) => [id, try_(() => MACH.machineById(id))]),
    apply: [MACH.machineApply({ post: 'grbl', maxRpm: 5 }, 'mill3-iso'), MACH.machineApply({ post: 'x' }, 'nope')],
    list: MACH.machineList(),
    postCode: [['mill3-iso', true], ['lathe-iso', false], ['lathe-iso', true], ['nope', true]].map(([id, l]) => MACH.machinePostCode(id, l)),
  },
  machlib: {
    ok: try_(() => ML.readMachineDef({ name: ' Shop ', kind: 'router', travel: [500, 300, 100], rpmMax: 18000, rapid: 9000, feedMax: 5000, toolChange: 0, pockets: 8, kin: 'bc', rotaryIn: 'head', rotary: { a: [-10, 10], b: [-20, 20] }, post: 'fanuc', note: ' n ' })),
    defaults: try_(() => ML.readMachineDef({ name: 'M' })),
    errs: [null, [], {}, { name: '' }, { name: 'x', kind: 'bad' }, { name: 'x', kin: 'q' }, { name: 'x', travel: [1, 2] }, { name: 'x', rotary: { a: [5, 1] } }, { name: 'x', post: 'q' }, { name: 'x', pockets: 1.5 }, { name: 'x', travel: [1, 'x', 3] }].map((x) => try_(() => ML.readMachineDef(x))),
  },
  cutmat: {
    ok: MT.readMaterial({ name: ' My ', base: 'steel', vc: 100, fzk: 0.003, fzMin: 0.006, fzMax: 0.08, drillVc: 0.6, frk: 0.015, note: ' hi ' }),
    bad: [null, {}, { name: '', base: 'steel' }, { name: 'a', base: 'x', vc: 100, fzk: 0.003, fzMin: 0.006, fzMax: 0.08, drillVc: 0.6, frk: 0.015 }, { name: 'a', base: 'steel', vc: 0, fzk: 0.003, fzMin: 0.006, fzMax: 0.08, drillVc: 0.6, frk: 0.015 }, { name: 'a', base: 'steel', vc: 100, fzk: 0.003, fzMin: 0.09, fzMax: 0.08, drillVc: 0.6, frk: 0.015 }].map((x) => MT.readMaterial(x)),
  },
  pattern: {
    clean: [null, {}, { kind: 'list', list: [[0, 0], [10, 0], [10, 0], [0, 20]], off: [1, 1, 2, 3, 9, -1] }, { kind: 'grid', nx: 2, ny: 2, dx: 10, dy: 5 }, { kind: 'grid', nx: 0 }, { kind: 'grid', nx: 2, dx: 0 }, { kind: 'grid', nx: 2, ny: 3, dx: 10, dy: 10 }, { kind: 'list', list: [[1, 2], [3]] }, { kind: 'grid', nx: 2, dx: 10, off: [0, 1, 2] }, { kind: 'grid', nx: 2, dx: 10, off: [0] }].map((x) => try_(() => PAT.cleanPattern(x))),
    places: [PAT.placesOf(PAT.cleanPattern({ kind: 'grid', nx: 2, ny: 2, dx: 10, dy: 5 })), PAT.placesOf(PAT.cleanPattern({ kind: 'list', list: [[1, 2], [1, 2], [3, 4]] }))],
  },
  fixtures: {
    ok: try_(() => FX.readFixtures([{ id: 'a', name: ' V ', kind: 'vise', x: 1, y: 2, z: 3, jawW: 120, jawH: 40, jawT: 20, opening: 60, base: 50 }, { id: 'b', kind: 'clamp', x: 0, y: 0, z: 0, l: 60, w: 20, h: 12, boltD: 10, boltH: 20 }, { id: 'c', kind: 'block', x: 0, y: 0, z: 0, turn: 90 }])),
    errs: [null, [], Array(25).fill({ id: 'a', kind: 'block' }), [{ id: 'a', kind: 'block' }, { id: 'a', kind: 'block' }], [{ id: 'a b', kind: 'block' }], [{ id: 'a', kind: 'nope' }], [{ id: 'a', kind: 'block', l: 0.1 }], [{ id: 'a', kind: 'block', turn: 400 }]].map((x) => try_(() => FX.readFixtures(x))),
    sizeKey: ['jawW', 'boltH', 'l'].map((k) => FX.sizeKey(k)),
  },
  tabs: [null, [], [[0, 0.5]], [[0, 0.5], [1, 1]], [[0, 0.5], [0, 0.6]], [[256, 0.5]], [[-1, 0.5]], [[0, 1.5]], [[0, 0.5, 0]], ['x'], [0, 1]].map((x) => TABS.cleanTabAt(x)),
  lead: { kinds: LEAD.LEAD_KINDS, length: LEAD.LEAD_LENGTH, newLead: [{}, { leadIn: 'arc' }, { leadOut: 'none' }, { startAt: [[0, 0.5]] }, { startAt: [] }, { leadIn: '' }].map((p) => LEAD.newLead(p)) },
  aux: {
    sketch: try_(() => C.readSketchGeo({ id: 'f2', loops: ['s1', 's2', 's1'], side: { s1: 'outside', s2: 'bad' }, use: { s2: 'detail' }, depth: 2 })),
    sketchBad: [null, { id: 'bad id', loops: [] }, { id: 'a', loops: ['a'], depth: 0.0001 }, { id: 'a', loops: [1] }].map((x) => try_(() => C.readSketchGeo(x))),
    blend: try_(() => C.readBlendLines([{ faces: ['f1.a', '?'], at: [1, 2, 3], rev: true }])),
    sides: [['outside', '', 'bad'], 'x'].map((x) => try_(() => C.readSides(x))),
    orient: [null, { tilt: 0, turn: 405 }, { tilt: 30 }, { tilt: 200, turn: 0 }, 5, [], { tilt: 0, turn: 999 }, { tilt: 30, turn: null }].map((x) => try_(() => C.readOrient(x))),
    twoSides: [null, {}, { about: 'x' }, { about: 'y', split: null, overlap: 1, pins: [[1, 2]], pinDia: 5, pinDepth: 0, pinTool: 'dr' }, { about: 'x', pins: [[1, 2, 3]] }, { about: 'x', split: 0.001 }, { about: 'x', overlap: 60 }, { about: 'x', pins: [[1, 2]], pinTool: 'x'.repeat(64) }, { about: 'x', pins: null }].map((x) => try_(() => C.readTwoSides(x))),
    posts: [null, [], [{ id: 'a', text: 'post a\non start\nraw hi\nend\n' }], [{ id: 'a b', text: '' }], [{ id: 'a', text: '' }], [{ id: 'a', text: 123 }], [{ id: 'a', text: 1 }], [{ id: 'a', text: 'post a\nbadline\n' }], [{ id: 'a', text: 'post a\n' }, { id: 'a', text: 'post a\n' }]].map((x) => try_(() => C.readPosts(x))),
    refusal: (() => {
      const mk = (f) => { const s = clone(C.newStudy()); f(s); return [C.patternRefusal(s), C.effectiveSetup(s)]; };
      return [
        mk(() => {}),
        mk((s) => { s.ops.push({ type: 'turnface', suppressed: false }); }),
        mk((s) => { s.ops.push({ type: 'turnface', suppressed: true }); }),
        mk((s) => { s.setup.stock.kind = 'cylinder'; }),
        mk((s) => { s.setup.sides = { about: 'x', overlap: 0.5 }; }),
        mk((s) => { s.setup.machine.kin = 'a'; }),
        mk((s) => { s.ops.push({ type: 'five', suppressed: false }); }),
        mk((s) => { s.ops.push({ type: 'face', orient: { tilt: 10, turn: 0 }, suppressed: false }); }),
        mk((s) => { s.ops.push({ type: 'face', orient: { tilt: 0, turn: 0 }, suppressed: false }); }),
        mk((s) => { s.setup.pattern = { kind: 'grid', nx: 2, ny: 1, dx: 10, dy: 0, list: [], order: 'op', off: [] }; }),
        mk((s) => { s.setup.pattern = { kind: 'grid', nx: 2, ny: 1, dx: 10, dy: 0, list: [], order: 'op', off: [] }; s.setup.stock.kind = 'cylinder'; }),
      ];
    })(),
  },
};

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
