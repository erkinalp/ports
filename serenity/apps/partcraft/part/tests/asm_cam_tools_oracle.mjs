// The Node oracle for cam-tools.js (0.16.0) and cam-holder.js `readHolder` (slice PAR-001): prints the FNV-1a 64 hash
// of each case the Rust test `cam_tools` (apps/partcraft/part/src/cam_tools.rs) compares.
//   node tests/asm_cam_tools_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own (0.5 `lang/en.json` with the 0.14.0 overlay `lang/0.14.0/en.json`), so
// messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_tools_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const CT = await import(new URL('cam-tools.js', appDir).href);
const H = await import(new URL('cam-holder.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e.message }; } };
const tool = (kind, extra = {}) => CT.readTool(CT.newTool(kind, { id: 's', ...extra }));
const normTool = (t) => ({ ...t, id: 'ID' });
const normMerge = (m) => ({ tools: m.tools.map(normTool), added: m.added.map(normTool), skipped: m.skipped, renumbered: m.renumbered });
const normCribs = (c) => ({ list: c.list.map((e) => ({ ...e, tools: e.tools.map(normTool) })), damaged: c.damaged });

out.consts = {
  KINDS: Object.fromEntries(Object.entries(CT.KINDS).map(([k, v]) => [k, { label: v.label, mills: v.mills, ...(v.lathe ? { lathe: true } : {}), ...(v.probe ? { probe: true } : {}) }])),
  LATHE_FEED: CT.LATHE_FEED, PROBE_FEED: CT.PROBE_FEED,
  MATERIALS: Object.fromEntries(Object.entries(CT.MATERIALS).map(([k, v]) => [k, { label: v.label, vc: v.vc, fzk: v.fzk, fzMin: v.fzMin, fzMax: v.fzMax, drillVc: v.drillVc, frk: v.frk }])),
  SPEEDS_SOURCE: CT.SPEEDS_SOURCE, speedsSource: CT.speedsSource(), HSS_FACTOR: CT.HSS_FACTOR,
  LIBRARY: [CT.LIBRARY_FORMAT, CT.LIBRARY_VERSION, CT.LIBRARY_MAX, CT.LIBRARY_BYTES, CT.LIBRARY_KEY],
  CRIB: [CT.CRIB_KEY, CT.CRIB_MAX],
  HOLDER: [H.HOLDER_SEGMENTS, H.HOLDER_LIMITS, H.HOLDERS_KEY, H.HOLDERS_MAX, H.HOLDERS_BYTES],
};

out.new = [
  ...['flat', 'ball', 'bull', 'drill', 'chamfer', 'face', 'turn', 'groove', 'probe', 'unknown'].map((k) => CT.newTool(k, { id: 'x' })),
  CT.newTool('flat', { id: 'p1', d: 8, number: 3, name: 'Custom', flutes: 4, holder: { name: 'H', stickout: 30, shankD: null, segments: [{ d0: 10, d1: 10, h: 20 }] } }),
  CT.newTool('flat', { id: 'p2', kind: 'ball' }),
  CT.newTool(undefined, { id: 'p3' }),
  normTool(CT.newTool()),
];

out.describe = [
  { kind: 'flat', d: 6 }, { kind: 'ball', d: 6.1234567 }, { kind: 'bull', d: 8, cornerR: 1 }, { kind: 'drill', d: 14, angle: 118 },
  { kind: 'chamfer', d: 12, angle: 90 }, { kind: 'face', d: 50 }, { kind: 'turn', d: 12.7, angle: 55, cornerR: 0.4 },
  { kind: 'groove', d: 3 }, { kind: 'probe', d: 6 }, { kind: 'x', d: 2.5 }, { d: 4 },
].map((t) => CT.describeTool(t));

const v = (kind, extra = {}) => CT.newTool(kind, { id: 'v', ...extra });
const holders = {
  ok: { name: 'H', stickout: 30, shankD: null, segments: [{ d0: 10, d1: 10, h: 20 }] },
  okShank: { name: '', stickout: 0.1, shankD: 0.05, segments: [{ d0: 0.1, d1: 0, h: 0.001 }] },
  noSegs: { stickout: 10, segments: [] },
  noSegsField: { stickout: 10 },
  segNotObj: { stickout: 10, segments: [null] },
  segArray: { stickout: 10, segments: [[]] },
  smallD: { stickout: 10, segments: [{ d0: 0.05, d1: 0.05, h: 1 }] },
  bigD: { stickout: 10, segments: [{ d0: 300.1, d1: 10, h: 1 }] },
  zeroH: { stickout: 10, segments: [{ d0: 10, d1: 10, h: 0 }] },
  bigH: { stickout: 10, segments: [{ d0: 10, d1: 10, h: 500.1 }] },
  badStick: { stickout: 500.1, segments: [{ d0: 10, d1: 10, h: 1 }] },
  zeroStick: { stickout: 0, segments: [{ d0: 10, d1: 10, h: 1 }] },
  badShank: { stickout: 10, shankD: 0.04, segments: [{ d0: 10, d1: 10, h: 1 }] },
  manySegs: { stickout: 10, segments: Array.from({ length: 9 }, () => ({ d0: 10, d1: 10, h: 1 })) },
  notObj: 5,
  nullValue: null,
  nameClean: { name: 'a\u0007b' + 'x'.repeat(100), stickout: 10, segments: [{ d0: 10, d1: 10, h: 1 }] },
};
out.holders = Object.fromEntries(Object.entries(holders).map(([k, h]) => [k, try_(() => H.readHolder(h))]));

out.validate = [
  ...['flat', 'ball', 'bull', 'drill', 'chamfer', 'face', 'turn', 'groove', 'probe'].map((k) => v(k)),
  v('flat', { d: 0.05 }), v('flat', { d: 250.5 }), v('flat', { number: 0 }), v('flat', { number: 1000 }), v('flat', { number: 1.5 }),
  v('flat', { flutes: 0 }), v('flat', { flutes: 21 }), v('flat', { flutes: 2.5 }), v('flat', { fluteLen: 0 }), v('flat', { fluteLen: 501 }),
  v('bull', { d: 8, cornerR: 4 }), v('bull', { d: 8, cornerR: 0 }), v('drill', { angle: 59 }), v('drill', { angle: 181 }),
  v('chamfer', { angle: 19 }), v('chamfer', { angle: 151 }), v('chamfer', { tipD: 12 }), v('chamfer', { tipD: -1 }),
  v('turn', { cornerR: 0 }), v('turn', { cornerR: 6 }), v('turn', { angle: 19 }), v('turn', { angle: 101 }),
  v('turn', { lead: 44 }), v('turn', { lead: 121 }), v('turn', { lead: 100, angle: 85 }),
  v('groove', { d: 3, cornerR: 2 }), v('groove', { d: 3, cornerR: 0 }),
  v('flat', { vc: 0 }), v('flat', { vc: -1 }), v('flat', { fz: 1e6 }), v('flat', { rpm: 2e6 }), v('flat', { feed: 0 }),
  v('flat', { holder: holders.ok }), v('flat', { holder: holders.noSegs }), v('flat', { holder: holders.smallD }),
  v('flat', { holder: holders.badStick }), v('flat', { holder: null }), v('flat', { holder: false }),
  { kind: 'x' }, {}, { kind: 'flat', d: 6, number: 1, flutes: 3, fluteLen: 20 },
].map((t) => CT.validateTool(t));

const raw = (o) => o;
out.read = [
  raw({ id: 't1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 't2', kind: 'flat', number: 2, d: 6.1234567, flutes: 2, fluteLen: 12.5, name: 'Mine', material: 'hss', vc: 120, fz: 0.02, rpm: 8000, feed: 500, lead: 60 }),
  raw({ id: 't3', kind: 'ball', number: 3, d: 6, flutes: 2, fluteLen: 18 }),
  raw({ id: 't4', kind: 'bull', number: 4, d: 8, flutes: 4, fluteLen: 22, cornerR: 1 }),
  raw({ id: 't5', kind: 'drill', number: 5, d: 14, flutes: 2, fluteLen: 60, angle: 118 }),
  raw({ id: 't6', kind: 'chamfer', number: 6, d: 12, flutes: 4, fluteLen: 6, angle: 90, tipD: 0 }),
  raw({ id: 't7', kind: 'face', number: 7, d: 50, flutes: 5, fluteLen: 6 }),
  raw({ id: 't8', kind: 'turn', number: 8, d: 12.7, flutes: 1, fluteLen: 12, cornerR: 0.4, angle: 55, lead: 93 }),
  raw({ id: 't9', kind: 'groove', number: 9, d: 3, flutes: 1, fluteLen: 15, cornerR: 0.2 }),
  raw({ id: 't10', kind: 'probe', number: 10, d: 6, flutes: 1, fluteLen: 50 }),
  raw({ id: 'n1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, name: 'a\u0007b' + 'x'.repeat(100) }),
  raw({ id: 'n2', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, name: 123 }),
  raw({ id: 'n3', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, name: '' }),
  raw({ id: 'n4', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, name: null }),
  raw({ id: 'm1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, material: 'hss' }),
  raw({ id: 'm2', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, material: 'gold' }),
  raw({ id: 'h1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, holder: holders.ok }),
  raw({ id: 'h2', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, holder: null }),
  raw({ id: 'h3', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, holder: holders.noSegs }),
  raw({ id: 'h4', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, holder: holders.nameClean }),
  raw({ id: 'o1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, vc: null, fz: null, rpm: null, feed: null }),
  raw({ id: 'x1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, extra: 'ignored' }),
  raw({ id: 'e1', kind: 'flat', number: 0, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e2', kind: 'flat', number: 1000, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e3', kind: 'flat', number: 2.5, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e4', kind: 'flat', number: 1, d: 0.05, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e5', kind: 'flat', number: 1, d: 0.06, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e6', kind: 'flat', number: 1, d: 250, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e7', kind: 'flat', number: 1, d: 250.1, flutes: 3, fluteLen: 20 }),
  raw({ id: 'e8', kind: 'flat', number: 1, d: 6, flutes: 0, fluteLen: 20 }),
  raw({ id: 'e9', kind: 'flat', number: 1, d: 6, flutes: 21, fluteLen: 20 }),
  raw({ id: 'e10', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 0 }),
  raw({ id: 'e11', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 500.1 }),
  raw({ id: 'e12', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, cornerR: -1 }),
  raw({ id: 'e13', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, cornerR: 125.1 }),
  raw({ id: 'e14', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, angle: 180.1 }),
  raw({ id: 'e15', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, tipD: 250.1 }),
  raw({ id: 'e16', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, lead: 180.1 }),
  raw({ id: 'e17', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, vc: 1e-7 }),
  raw({ id: 'e18', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, vc: 1e6 }),
  raw({ id: 'e19', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, rpm: 999999 }),
  raw({ id: 'e20', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, feed: 1.5 }),
  raw({ id: 'e21', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20, cornerR: null, angle: null, tipD: null, lead: null }),
  raw({ id: '', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'a b', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'a'.repeat(41), kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'ok_id-1', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 5, kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'k1', kind: 'lathe', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'k2', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({ id: 'k3', kind: 'Flat', number: 1, d: 6, flutes: 3, fluteLen: 20 }),
  raw({}),
  raw(null),
  raw(5),
  raw('x'),
  raw([]),
].map((j) => try_(() => CT.readTool(j)));

out.speeds = [
  [tool('flat'), null, null],
  ...['aluminum', 'steel', 'stainless', 'brass', 'plastic', 'wood', 'unknown'].map((m) => [tool('flat'), m, null]),
  [tool('flat', { material: 'hss' }), 'steel', null],
  [tool('ball'), null, null], [tool('bull'), null, null], [tool('drill'), 'steel', null], [tool('chamfer'), null, null],
  [tool('face'), null, null], [tool('probe'), null, null], [tool('probe', { feed: 250 }), null, null],
  [tool('flat', { vc: 150 }), null, null], [tool('flat', { fz: 0.02 }), null, null], [tool('flat', { rpm: 5000 }), null, null],
  [tool('flat', { feed: 300 }), null, null], [tool('flat', { vc: 150, fz: 0.02, rpm: 5000, feed: 300 }), null, null],
  [tool('flat'), null, { maxRpm: 500 }], [tool('flat'), null, { maxRpm: 200000, minRpm: 50000 }], [tool('flat'), null, { maxRpm: 0 }],
  [tool('flat'), null, { minRpm: 1000000 }],
  [tool('flat'), { name: 'My alu', base: 'aluminum', vc: 150, fzk: 0.004, fzMin: 0.01, fzMax: 0.09, drillVc: 0.5, frk: 0.01 }, null],
  [tool('drill'), { name: 'My alu', base: 'aluminum', vc: 150, fzk: 0.004, fzMin: 0.01, fzMax: 0.09, drillVc: 0.5, frk: 0.01 }, null],
  [tool('probe'), { name: 'My alu', base: 'aluminum', vc: 150, fzk: 0.004, fzMin: 0.01, fzMax: 0.09, drillVc: 0.5, frk: 0.01 }, null],
  [tool('flat'), { vc: 150, fzk: 0.004, fzMin: 0.01, fzMax: 0.09, drillVc: 0.5, frk: 0.01 }, null],
  [tool('turn'), 'steel', null], [tool('groove'), 'brass', null], [tool('turn', { rpm: 2000 }), null, null],
  [tool('groove', { material: 'hss' }), null, null], [tool('turn'), null, { maxRpm: 1000 }],
].map(([t, m, machine]) => (m === null ? (machine === null ? CT.speeds(t) : CT.speeds(t, undefined, machine)) : (machine === null ? CT.speeds(t, m) : CT.speeds(t, m, machine))));

const ownAlu = { name: 'My alu', base: 'aluminum', vc: 150, fzk: 0.004, fzMin: 0.01, fzMax: 0.09, drillVc: 0.5, frk: 0.01 };
out.lathe = [
  CT.latheSpeeds(tool('turn')),
  CT.latheSpeeds(tool('turn'), 'steel'),
  CT.latheSpeeds(tool('turn'), 'aluminum', {}, 25),
  CT.latheSpeeds(tool('turn'), 'aluminum', {}, 12.5),
  CT.latheSpeeds(tool('groove')),
  CT.latheSpeeds(tool('turn', { rpm: 3000 }), 'aluminum', { maxRpm: 2000 }),
  CT.latheSpeeds(tool('turn', { vc: 300 })),
  CT.latheSpeeds(tool('groove', { fz: 0.1 })),
  CT.latheSpeeds(tool('groove', { fz: 0.1 }), ownAlu),
  CT.latheSpeeds(tool('turn'), 'aluminum', { maxRpm: 0 }),
  CT.latheSpeeds(tool('turn'), 'aluminum', { maxRpm: 5000 }, 100),
].map((sp) => ({ sp, rpms: [50, 10, 0.1].map((d) => CT.latheRpm(sp, d)) }));

out.profile = ['flat', 'ball', 'bull', 'drill', 'chamfer', 'face', 'turn', 'groove', 'probe'].map((kind) => {
  const pr = CT.profile(tool(kind));
  return { R: pr.R, h: [0, 0.5, 1, 2, 2.999, 3, 3.001, 4, 5, 10].map((p) => pr.h(p)), tip: pr.tip === undefined ? null : pr.tip };
});

out.starter = CT.starterLibrary();

const lib = CT.starterLibrary();
out.export = [CT.exportLibrary(lib), CT.exportLibrary(lib, 'My Tools'), CT.exportLibrary(lib, 'a\u0007b' + 'x'.repeat(100)), CT.exportLibrary([], 'Empty')];

const l1 = { format: CT.LIBRARY_FORMAT, version: 1, name: 'L', tools: lib.slice(0, 2).map(({ id, ...rest }) => rest) };
const l2 = { format: CT.LIBRARY_FORMAT, version: 2, name: 'V2', tools: [...lib.slice(0, 1).map(({ id, ...rest }) => rest), { kind: 'router', d: 6, flutes: 2 }, ...lib.slice(1, 2).map(({ id, ...rest }) => rest)] };
const badTool = { id: 'x', kind: 'flat', number: 1, d: 6, flutes: 3, fluteLen: 20 };
const l3 = { format: CT.LIBRARY_FORMAT, version: 1, tools: [badTool, { ...badTool, d: 0 }] };
out.readlib = [
  try_(() => CT.readLibrary(l1)),
  try_(() => CT.readLibrary(JSON.stringify(l1))),
  try_(() => CT.readLibrary(l2)),
  try_(() => CT.readLibrary({ format: 'partcraft-tool-library', version: 1, tools: [] })),
  try_(() => CT.readLibrary({ format: 'x', version: 1, tools: [] })),
  try_(() => CT.readLibrary(null)),
  try_(() => CT.readLibrary('[]')),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, tools: [] })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: 0, tools: [] })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: 3, tools: [] })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: 2.5, tools: [] })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: '1', tools: [] })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: 1, tools: 'x' })),
  try_(() => CT.readLibrary({ format: CT.LIBRARY_FORMAT, version: 1, tools: new Array(501).fill(badTool) })),
  try_(() => CT.readLibrary(' '.repeat(2000001))),
  try_(() => CT.readLibrary('{not json')),
  try_(() => CT.readLibrary(l3)),
];

const ta = tool('flat');
out.same = [
  [ta, ta],
  [ta, tool('flat', { d: 8 })],
  [tool('flat', { holder: holders.ok }), tool('flat', { holder: holders.ok })],
  [tool('flat', { holder: holders.okShank }), tool('flat', { holder: holders.ok })],
  [tool('flat', { holder: holders.ok }), tool('flat')],
  [tool('flat', { material: 'hss' }), tool('flat')],
  [tool('flat', { lead: 60 }), tool('flat')],
  [CT.newTool('flat', { id: 'a' }), CT.newTool('flat', { id: 'b' })],
].map(([a, b]) => CT.sameTool(a, b));

const m1 = tool('flat', { number: 1, d: 6 });
const m2 = tool('flat', { number: 2, d: 8 });
const m3 = tool('flat', { number: 2, d: 10 });
const m4 = tool('ball', { number: 1, d: 6 });
const full999 = Array.from({ length: 999 }, (_, i) => ({
  id: 'x' + i, kind: 'flat', number: i + 1, d: 6, flutes: 3, fluteLen: 20, cornerR: 0, angle: 0, tipD: 0, material: 'carbide',
  vc: null, fz: null, rpm: null, feed: null, lead: 93,
}));
out.merge = [
  normMerge(CT.mergeTools([], [])),
  normMerge(CT.mergeTools([m1], [m1])),
  normMerge(CT.mergeTools([m1], [m2])),
  normMerge(CT.mergeTools([m1, m2], [m1, m3, m4])),
  normMerge(CT.mergeTools([], lib.slice(0, 3))),
  normMerge(CT.mergeTools(lib.slice(0, 2), lib.slice(1, 4))),
  try_(() => CT.mergeTools(full999, [tool('flat', { number: 1, d: 7 })])),
].map((x) => (x && x.error ? x : normMerge(x)));

const mk = (init = {}, failSet = false) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => { if (failSet) throw new Error('full'); m.set(k, v); }, dump: () => Object.fromEntries(m) };
};
const st = mk();
const stFail = mk({}, true);
const sr = (r) => (r && typeof r === 'object' ? { ok: r.ok, added: r.added.map(normTool), skipped: r.skipped, renumbered: r.renumbered } : r);
const stored = (s) => { const raw = s.getItem(CT.LIBRARY_KEY); return raw ? JSON.parse(raw).tools.map(normTool) : null; };
const save1 = sr(CT.saveToLibrary(lib.slice(0, 2), st));
const stored1 = stored(st);
const save2 = sr(CT.saveToLibrary(lib.slice(0, 2), st));
const save3 = sr(CT.saveToLibrary([tool('flat', { number: 2, d: 9 })], st));
out.store = {
  empty: CT.savedLibrary(mk()),
  noStorage: sr(CT.saveToLibrary(lib.slice(0, 1), null)),
  failSet: sr(CT.saveToLibrary(lib.slice(0, 1), stFail)),
  save1, stored1, save2, save3,
  removed: [CT.removeFromLibrary(0, st), CT.savedLibrary(st).map(normTool), CT.removeFromLibrary(99, st), CT.removeFromLibrary(-1, st), CT.removeFromLibrary(0, null)],
  failRemove: CT.removeFromLibrary(0, stFail),
  numbers: (() => { const r = try_(() => CT.saveToLibrary([tool('flat', { number: 1, d: 7 })], mk({ [CT.LIBRARY_KEY]: CT.exportLibrary(full999.slice(0, 500)) }))); return r && r.error ? r : sr(r); })(),
};

const cst = mk();
const cstFail = mk({}, true);
const c1 = tool('flat', { number: 1, d: 6 });
const c2 = tool('ball', { number: 2, d: 8 });
const c3 = tool('ball', { number: 3, d: 10 });
const cribRes = {};
cribRes.empty = normCribs(CT.savedCribs(cst));
cribRes.noStorage = normCribs(CT.savedCribs(null));
cribRes.name = CT.saveCrib('  ', [c1], cst);
cribRes.emptyTools = CT.saveCrib('A', [], cst);
cribRes.many = CT.saveCrib('A', new Array(501).fill(c1), cst);
cribRes.badTools = CT.saveCrib('A', [{ kind: 'flat' }], cst);
cribRes.save1 = CT.saveCrib('  A   crib ', [c1], cst);
cribRes.save2 = CT.saveCrib('Two', [c2], cst);
cribRes.exists = CT.saveCrib('A crib', [c3], cst);
cribRes.replace = CT.saveCrib('a  CRIB', [c3], cst, { replace: true });
cribRes.renameName = CT.renameCrib('A crib', '  ', cst);
cribRes.renameGone = CT.renameCrib('Nope', 'X', cst);
cribRes.renameExists = CT.renameCrib('A crib', 'Two', cst);
cribRes.rename = CT.renameCrib('A crib', 'Renamed', cst);
cribRes.renameFail = CT.renameCrib('Renamed', 'Other', cstFail);
cribRes.list = normCribs(CT.savedCribs(cst));
cribRes.del = [CT.deleteCrib('Renamed', cst), CT.deleteCrib('Renamed', cst)];
cribRes.saveFail = CT.saveCrib('Fail', [c1], cstFail);
const fullCribs = Array.from({ length: 50 }, (_, i) => ({ name: 'C' + i, tools: [c1].map(({ id, ...rest }) => rest) }));
const cstFull = mk({ [CT.CRIB_KEY]: JSON.stringify({ version: 1, cribs: fullCribs }) });
cribRes.full = [CT.saveCrib('New', [c1], cstFull), CT.savedCribs(cstFull).list.length];
const cstDam = mk({ [CT.CRIB_KEY]: '{broken' });
cribRes.damaged = normCribs(CT.savedCribs(cstDam));
cribRes.repair = CT.saveCrib('Fixed', [c1], cstDam);
cribRes.damagedKept = [cstDam.getItem(CT.CRIB_KEY + '.damaged'), normCribs(CT.savedCribs(cstDam))];
const mixed = [fullCribs[0], { name: 'bad' }, 5, { name: '', tools: [c1] }];
const cstMix = mk({ [CT.CRIB_KEY]: JSON.stringify({ version: 1, cribs: mixed }) });
cribRes.mixed = [normCribs(CT.savedCribs(cstMix)), CT.saveCrib('New', [c1], cstMix)];
cribRes.mixedKept = JSON.parse(cstMix.getItem(CT.CRIB_KEY)).cribs.length;

const cstImp = mk();
const fileA = CT.exportLibrary([c1, c3], 'Imported');
const fileNoName = CT.exportLibrary([c1], '');
const fileEmpty = CT.exportLibrary([], '');
const longName = 'N'.repeat(80);
const fileLong = CT.exportLibrary([c2], longName);
cribRes.imp = [
  CT.importCrib(fileA, 'F', cstImp),
  CT.importCrib(fileA, 'F', cstImp),
  CT.importCrib(JSON.parse(fileA), 'F', cstImp),
  CT.importCrib(fileNoName, 'Fallback', cstImp),
  CT.importCrib(fileNoName, '  ', cstImp),
  CT.importCrib(fileEmpty, 'F', cstImp),
  try_(() => CT.importCrib('{bad', 'F', cstImp)),
  CT.importCrib(fileLong, 'F', cstImp),
  CT.importCrib(fileLong, 'F', cstImp),
  CT.importCrib(fileA, 'F', cstFail),
];
cribRes.impList = normCribs(CT.savedCribs(cstImp));
out.cribs = cribRes;

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
