// The Node oracle for preserved blocks: `named_views` (named-views.js), `motion_trace_read` (motion-trace-read.js) and
// `asm_motion` (readMotionSpec in assembly.js). Prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `preserved_views_motion_traces_match_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_preserved_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { pathToFileURL } from 'node:url';

const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  '  catch (e) {',
  "    if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) {",
  "      return { url: 'data:text/javascript,export const MANUFACTURERS=[];export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true };",
  '    }',
  '    throw e;',
  '  }',
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
import { readFileSync } from 'node:fs';
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const NV = await import(new URL('named-views.js', appDir).href);
const MT = await import(new URL('motion-trace-read.js', appDir).href);
const ASM = await import(new URL('assembly.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const cam = (eye = [10, 20, 30], target = [0, 0, 0], up = [0, 0, 1], half = 50, lens = 'parallel') => ({ eye, target, up, half, lens });
const hide = (b = ['p1'], s = ['f1'], planes = false) => ({ bodies: b, sketches: s, planes });
const out = {};

out.consts = { MAX_VIEWS: NV.MAX_VIEWS, NAME_MAX: NV.NAME_MAX, MAX_HIDDEN: NV.MAX_HIDDEN };
out.cleanName = [NV.cleanName('  View  1  '), NV.cleanName('a\u0001b\tc'), NV.cleanName(null), NV.cleanName('x'.repeat(120))];
out.goodCam = [
  NV.goodCam(cam()), NV.goodCam(cam([0, 0, 0])), NV.goodCam(cam([10, 0, 0])), NV.goodCam(cam([10, 0, 0], [0, 0, 0], [1, 0, 0])),
  NV.goodCam(cam([10, 20, 30], [0, 0, 0], [0, 0, 1], 50, 'perspective')), NV.goodCam(cam([10, 20, 30], [0, 0, 0], [0, 0, 1], 50, 'odd')),
  NV.goodCam({}), NV.goodCam(null), NV.goodCam(cam([10, 20, 30], [0, 0, 0], [0, 0, 1], 0)), NV.goodCam(cam([1e13, 0, 0])),
];

const rawGood = [
  { id: 'v1', name: 'Front', cam: cam(), hide: hide() },
  { id: 'v2', name: 'Front', cam: cam([0, 10, 0], [0, 0, 0], [0, 0, 1], 25, 'perspective'), hide: hide([], [], true) },
  { id: 'v3', name: '  Side  ', cam: cam(), hide: hide(['p1', 'p2'], ['f2']) },
];
out.readViews = [
  JSON.parse(JSON.stringify(NV.readViews(null))), JSON.parse(JSON.stringify(NV.readViews([]))),
  JSON.parse(JSON.stringify(NV.readViews(rawGood))),
  ...([
    'notarray', [{ id: 'v1' }],
  ].map((x) => (x === 'notarray' ? { bad: NV.readViews({}).bad, n: NV.readViews({}).views.length } : { bad: NV.readViews(x).bad, n: NV.readViews(x).views.length }))),
  {
    b1: NV.readViews([{ id: 'v1', name: 'A', cam: cam(), hide: hide() }, { id: 'v1', name: 'B', cam: cam(), hide: hide() }]).bad,
    b2: NV.readViews([{ id: 'v01', name: 'A', cam: cam(), hide: hide() }]).bad,
    b3: NV.readViews([{ id: 'v1', name: '', cam: cam(), hide: hide() }]).bad,
    b4: NV.readViews([{ id: 'v1', name: 'A', cam: cam(), hide: { bodies: [''], sketches: [], planes: false } }]).bad,
    b5: NV.readViews([{ id: 'v1', name: 'A', cam: cam(), hide: { bodies: [], sketches: [], planes: 'no' } }]).bad,
    b6: NV.readViews([{ id: 'v1', name: 'x'.repeat(81), cam: cam(), hide: hide() }]).bad,
    b7: NV.readViews([{ id: 'v1', name: 'A', cam: cam([0, 0, 0]), hide: hide() }]).bad,
  },
];

const doc0 = { savedViews: JSON.parse(JSON.stringify(NV.readViews(rawGood).views)) };
out.ops = (() => {
  const doc = JSON.parse(JSON.stringify(doc0));
  const added = NV.addView(doc, { name: 'Front', cam: cam([5, 5, 5]), hide: hide([], [], false) });
  const addedEmpty = NV.addView(doc, { name: '   ', cam: cam(), hide: hide() });
  const addedBadCam = NV.addView(doc, { name: 'X', cam: cam([0, 0, 0]), hide: hide() });
  const renamed = NV.renameView(doc, added.id, 'Front');
  const renamedSame = NV.renameView(doc, added.id, 'Front 2');
  const missingRename = NV.renameView(doc, 'v99', 'Q');
  const updated = NV.updateView(doc, 'v1', { cam: cam([1, 2, 3], [0, 0, 0], [0, 1, 0], 10, 'perspective'), hide: hide(['p9'], ['f9'], true) });
  const updatedBad = NV.updateView(doc, 'v1', { cam: cam([0, 0, 0]), hide: hide() });
  const moved = NV.moveView(doc, added.id, -1);
  const movedBad = NV.moveView(doc, added.id, -99);
  const removed = NV.removeView(doc, 'v3');
  const removedBad = NV.removeView(doc, 'v99');
  NV.cleanViews(doc, { body: (id) => id !== 'p9', sketch: (id) => id !== 'f9' });
  return { doc, added, addedEmpty, addedBadCam, renamed, renamedSame, missingRename, updated, updatedBad, moved, movedBad, removed, removedBad };
})();
out.unique = (() => {
  const doc = JSON.parse(JSON.stringify(doc0));
  return {
    u1: NV.uniqueName(doc, 'Side'), u2: NV.uniqueName(doc, 'Front'), u3: NV.uniqueName(doc, 'Side', 'v1'),
    d1: NV.defaultName(doc, (n) => 'View ' + n), d2: NV.defaultName(doc, (n) => (n === 4 ? 'Front' : 'Other ' + n)),
    fv: NV.findView(doc, 'v2'), fvNull: NV.findView(doc, 'v99'), lv: NV.listViews(doc).length, lvNull: NV.listViews({}).length,
  };
})();
out.removeLast = (() => {
  const doc = { savedViews: [JSON.parse(JSON.stringify(doc0.savedViews[0]))] };
  const ok = NV.removeView(doc, 'v1');
  return { ok, hasKey: Object.prototype.hasOwnProperty.call(doc, 'savedViews') };
})();
out.camFrame = NV.camFrame(cam([10, 20, 30], [0, 0, 0], [0, 0, 1], 50));

// readMotionSpec (assembly.js)
out.motion = [
  ASM.readMotionSpec(null, ['i1'], ['j1']),
  ASM.readMotionSpec([], ['i1'], ['j1']),
  ASM.readMotionSpec({ joint: 'j9' }, ['i1'], ['j1']),
  ASM.readMotionSpec({ joint: 'j1' }, ['i1'], ['j1']),
  ASM.readMotionSpec({
    joint: 'j1', key: 'Angle', from: 5, to: 5000, duration: 0.0001, steps: 12.6, law: 'ease-in', clearance: false, limit: 3,
    tracks: [{ inst: 'i1', at: [1, 2, 3], name: 'A' }, { inst: 'i2', at: [1, 2, 3] }, { inst: 'i1', at: [4, 5], name: 'x'.repeat(100) }, { inst: 'i1', at: [1, 1e8, 2] }],
    stop: true, stopSets: true, stopIgnore: [['i1', 'i1'], ['i1', 'i2'], ['i1']],
  }, ['i1'], ['j1']),
  ASM.readMotionSpec({
    joint: 'j1', key: 'bad key!', from: -9999999, to: 'x', duration: 99999, steps: 0, law: 'BAD LAW', clearance: true, limit: -1,
    tracks: 'no', stop: false,
  }, ['i1'], ['j1']),
  ASM.readMotionSpec({ joint: 'j1', stop: false, stopSets: true, stopIgnore: 'x' }, ['i1'], ['j1']),
];

// readTraces (motion-trace-read.js)
const trace1 = {
  id: 't1', name: 'Path 1', point: { inst: 'i2', at: [1, 2, 3], face: 'f1', off: [0, 1, 0] },
  study: { joint: 'j3', key: 'angle', from: 0, to: 90, duration: 2, steps: 24, law: 'ease', stop: true, stopVolume: 0.02, stopIgnore: [['i1', 'i2'], ['bad']] },
  relativeTo: 'i4', frame: Array(16).fill(0).map((_, i) => i), pts: [[0, 0, 0], [1, 1, 1]], t: [0, 1], hidden: true, stale: true,
};
const trace2 = { id: 't2', name: '', point: { inst: 'i20', at: null }, study: { joint: 'j30', from: 1, to: 2, duration: 1, steps: 2 }, pts: [[0, 0, 0]], t: [0] };
const badTraces = [
  null, { id: 'x1', point: { inst: 'i1' }, study: { joint: 'j1', from: 0, to: 1, duration: 1, steps: 1 }, pts: [[0, 0, 0]], t: [0] },
  { id: 't3', point: { inst: 'i1' }, study: { joint: 'j1', from: 0, to: 1, duration: 1, steps: 1 }, pts: [], t: [] },
  { id: 't4', point: { inst: 'i1' }, study: { joint: 'j1', from: 0, to: 1, duration: 1, steps: 1 }, pts: [[0, 0, 0]], t: [] },
  { id: 't5', point: { inst: 'i1' }, study: { joint: 'j1', from: 0, to: NaN, duration: 1, steps: 1 }, pts: [[0, 0, 0]], t: [0] },
  { id: 't6', point: { inst: 'i1' }, study: { joint: 'j1', from: 0, to: 1, duration: 1, steps: 1 }, pts: [[0, 0]], t: [0] },
];
const takeT = (id, re) => { if (!re.test(id)) throw new Error('bad id'); return id; };
out.traces = [
  MT.readTraces(null, takeT), MT.readTraces({}, takeT),
  MT.readTraces([trace1, trace2], takeT),
  MT.readTraces(badTraces, takeT),
  MT.readTraces([
    { ...trace2, id: 't7', point: { inst: 'i1' }, study: { ...trace2.study, joint: 'j1' }, relativeTo: 'i9', stop: true },
    { ...trace1, id: 't8', study: { ...trace1.study, key: 'BAD!', law: 'BAD+LAW' } },
  ], takeT),
];

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
