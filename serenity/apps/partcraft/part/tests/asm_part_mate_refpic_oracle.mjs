// The Node oracle for mate-read.js (`MATE_INTO`, `MATE_JOINTS`, `readMate`, `readStdPart`), refpic.js (`planeFrame`,
// `cleanPics`), refpic-file.js (`usesRefPics`, `picsOf`, `setPics`, `readRefPics`, `takeDropped`) and the part keys `mate`,
// `stdPart`, `refpics` / `refpicData`: prints the FNV-1a 64 hash of each case the Rust test
// `part_mate_and_refpics_match_the_js_under_node` compares.
//   node tests/asm_part_mate_refpic_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  '  catch (e) {',
  "    if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) {",
  "      return { url: 'data:text/javascript,export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true };",
  '    }',
  '    throw e;',
  '  }',
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const P = await import(new URL('part.js', appDir).href);
const MR = await import(new URL('mate-read.js', appDir).href);
const RP = await import(new URL('refpic.js', appDir).href);
const RF = await import(new URL('refpic-file.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const tryIt = (fn) => { try { return fn(); } catch (e) { return { error: e.message }; } };
const out = {};
out.consts = { MATE_INTO: MR.MATE_INTO, MATE_JOINTS: MR.MATE_JOINTS };
const ids = new Set(['f1', 'f2', 'f3']);
const face = { kind: 'base', name: 'top' };
const mate = (extra) => ({ into: 'hole', face, dmin: 2, dmax: 10, joint: 'revolute', ...extra });
out.mate = [
  null, {}, [], 'x', mate({}), mate({ into: 'shaft', joint: 'rigid', angle: 45, offset: 1.5, thread: 3, at: [1, 2, 3] }),
  mate({ into: 'bad' }), mate({ joint: 'bad' }), mate({ dmin: 0 }), mate({ dmax: 2.1e6 }), mate({ dmin: 5, dmax: 4 }),
  mate({ face: { kind: 'base', name: 'bad' } }), mate({ face: { kind: 'ref', feature: 'f1' } }), mate({ face: { kind: 'face', feature: 'f2', face: 'start' } }), mate({ face: { kind: 'ref', feature: 'f9' } }),
  mate({ angle: 4000, offset: 2e6 }), mate({ angle: -3600, offset: -1e6 }), mate({ thread: 0 }), mate({ thread: 1e5 }),
  mate({ axis: { feature: 'f2', index: 3 }, at: [1, 2, 3] }), mate({ axis: { feature: 'f2' } }), mate({ axis: { feature: 'f2', index: 0 } }),
  mate({ axis: { feature: 'f2', index: 10000 }, at: [1, 2, 3] }), mate({ axis: { feature: 'f2', index: 1.5 }, at: [1, 2, 3] }), mate({ axis: { feature: 'f2', index: -1 }, at: [1, 2, 3] }),
  mate({ axis: { feature: 'x1' }, at: [1, 2, 3] }), mate({ axis: { feature: 'f2' }, at: [1, 2] }), mate({ axis: 'f2', at: [1, 2, 3] }), mate({ at: [1, 2, 3.0000001] }), mate({ at: [1, 2, 1e9] }), mate({ at: [1, 2, 1e9 + 1] }),
].map((raw) => MR.readMate(raw, P.readPlane, ids));
const std = (extra) => ({ family: 'iso4762', size: 'M6', ...extra });
out.std = [
  null, {}, [], 'x', std({}), std({ length: 20 }), std({ length: 0 }), std({ length: 1e5 }), std({ length: 1e5 + 1 }),
  std({ family: 'ISO4762' }), std({ family: 'bad_family' }), std({ family: 'a'.repeat(31) }), std({ size: '' }), std({ size: 's'.repeat(31) }), std({ size: 5 }),
  std({ thread: 'modelled', clearance: 0.2 }), std({ thread: 'modelled' }), std({ thread: 'modelled', clearance: 5.1 }), std({ thread: 'other', clearance: 0.2 }),
  std({ check: { cls: '8.8' } }), std({ check: { cls: '8.8', cond: 'oiled', share: 0.75, tap: 'steel' } }), std({ check: { cls: 'bad', cond: 'bad', share: 1, tap: 'bad' } }),
  std({ check: {} }), std({ check: { cls: 'A2-70', share: 0.5, cond: 'coated', tap: 'plastic' } }), std({ check: 'x' }),
  std({ thread: 'modelled', clearance: 0.2, check: { cls: '10.9', cond: 'dry', share: 0.9, tap: 'aluminium' } }),
];
out.std = out.std.map((raw) => MR.readStdPart(raw));
out.planeFrame = [
  tryIt(() => RP.planeFrame([0, 0, 0], [0, 0, 1])), tryIt(() => RP.planeFrame([1, 2, 3], [1, 0, 0])), tryIt(() => RP.planeFrame([0, 0, 0], [0, 0, -1])),
  tryIt(() => RP.planeFrame([0, 0, 0], [0, 1, 0])), tryIt(() => RP.planeFrame([0, 0, 0], [0, 0, 1], [0, 1, 0])), tryIt(() => RP.planeFrame([0, 0, 0], [1, 1, 0], [1, -1, 0])),
  tryIt(() => RP.planeFrame([0, 0, 0], [0, 0, 0])), tryIt(() => RP.planeFrame([0, 0], [0, 0, 1])), tryIt(() => RP.planeFrame([0, 0, 0], [1, 0, 1], [0, 0, 1])),
];
const DATA = 'data:image/png;base64,AAAA';
const pl = (extra) => ({ o: [0, 0, 0], n: [0, 0, 1], x: [1, 0, 0], ...extra });
const pic = (extra) => ({ id: 'p1', name: 'Pic', data: DATA, iw: 100, ih: 50, plane: pl({}), cx: 10, cy: -5, width: 25, angle: 30, flipH: false, flipV: false, opacity: 0.6, locked: false, hidden: false, ...extra });
out.cleanPics = [
  null, {}, 'x', [],
  [pic({})], [pic({ id: 'p1', name: 'n'.repeat(90), flipH: true, flipV: true, locked: true, hidden: true, opacity: 2, plane: pl({ n: [1, 0, 0] }) })],
  [pic({ id: 'bad id' }), null, 5, pic({ id: 'p2', data: 'data:image/gif;base64,AAAA' }), pic({ id: 'p3', data: 'x' }), pic({ id: 'p4', iw: 0 }), pic({ id: 'p5', iw: 1.5 }), pic({ id: 'p6', plane: { o: [0, 0, 0], n: [0, 0, 1] } }), pic({ id: 'p7', plane: { o: [0, 0, 0], n: [0, 0, 0], x: [1, 0, 0] } })],
  [pic({ id: 'p8', cx: 'x' }), pic({ id: 'p9', width: 0 }), pic({ id: 'p10', width: 1e7 + 1 }), pic({ id: 'p11', opacity: -1, name: 5 }), pic({ id: 'p12', opacity: 0.5, width: 1 })],
  Array.from({ length: 26 }, (_, i) => pic({ id: 'q' + i })),
  [pic({ id: 'r1', data: DATA + '=' + 'A'.repeat(10), plane: pl({ n: [0, 0, -1] }) })],
].map((raw) => RP.cleanPics(raw));
const partPics = { refpics: [pic({ data: undefined, img: 'i1', name: 'A' }), pic({ id: 'p2', data: undefined, img: 'i9' })], refpicData: [{ id: 'i1', data: DATA }, { id: 'i2', data: DATA }] };
partPics.refpics = Object.values(partPics.refpics).map((p) => { const { data: _d, ...rest } = p; return rest; });
out.refFileHelpers = (() => {
  const a = { refpics: [{ id: 'a', img: 'i1', name: 'A', cx: 1 }, { id: 'b', img: 'i2' }], refpicData: [{ id: 'i1', data: DATA }, { id: 'i2', data: 'data:image/jpeg;base64,AA' }] };
  const pics = RF.picsOf(a);
  const b = { refpics: [{ id: 'x', img: 'i5' }], refpicData: [{ id: 'i5', data: DATA }] };
  RF.setPics(b, []);
  const c = {};
  RF.setPics(c, [{ id: 'n1', img: 'j1', name: 'N', data: DATA }, { id: 'n2', img: 'j2', name: 'N2', data: 'data:image/webp;base64,BB' }]);
  const d = {};
  RF.setPics(d, [{ id: 'n1', img: 'j1', data: DATA }, { id: 'n3', img: 'j1', name: 'dup', data: 'data:image/png;base64,CC' }]);
  return { uses: [RF.usesRefPics({ refpics: null }), RF.usesRefPics({}), RF.usesRefPics({ refpics: [] }), RF.usesRefPics({ refpics: [{}] }), RF.usesRefPics({ refpics: 'x' }), RF.usesRefPics({ refpics: { length: 2 } })], pics, b, c, d };
})();
out.refFileRead = (() => {
  const data = [{ id: 'i1', data: DATA }, { id: 'i2', data: 'data:image/jpeg;base64,AA' }, { id: 'bad id', data: DATA }, { id: 'i3', data: 5 }, null, 5];
  const pics = [
    { id: 'p1', img: 'i1', name: 'A', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 },
    { id: 'p1', img: 'i2', name: 'dup id', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 },
    { id: 'p2', img: 'i9', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 },
    { id: 'p3', img: 'i2', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 },
    { id: 'p4', img: 'i1', iw: 0, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 },
    { id: 'p5', img: 'i1', iw: 10, ih: 10, plane: { o: [0, 0, 0], n: [0, 0, 1], x: [1, 0, 0] }, cx: 0, cy: 0, width: 1, angle: 0 },
    null, 5, { id: 'bad id', img: 'i1' },
  ];
  const manyData = Array.from({ length: 50 }, (_, i) => ({ id: 'd' + i, data: DATA }));
  const manyPics = [{ id: 'pd', img: 'd48', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 }, { id: 'pe', img: 'd47', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 }];
  const cases = [RF.readRefPics(null, null), RF.readRefPics([], []), RF.readRefPics(pics, data), RF.readRefPics(pics, null), RF.readRefPics([{ id: 'p1', img: 'i1', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0, name: 'n'.repeat(90) }], data), RF.readRefPics(manyPics, manyData), RF.readRefPics('x', data), RF.readRefPics(pics, 'x')];
  return { cases };
})();
out.take = (() => { const a = RF.takeDropped(); const b = RF.takeDropped(); return [a, b]; })();
const R = (extra) => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [], ...extra });
out.partMate = [null, {}, mate({}), mate({ into: 'bad' }), std({}), std({ check: { cls: '8.8' }, thread: 'modelled', clearance: 0.2 })].map((v, i) => R(i < 4 ? { mate: v } : { stdPart: v }));
out.partRefpics = [
  null, {}, [], [{ id: 'p1', img: 'i1', name: 'A', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 }],
].map((refpics) => R({ refpics, refpicData: [{ id: 'i1', data: DATA }] }));
out.partCombined = R({
  mate: mate({ axis: { feature: 'f2', index: 2 }, thread: 2.5 }), stdPart: std({ length: 12, check: { cls: '8.8', cond: 'oily', tap: 'steel', share: 0.9 } }),
  refpics: [{ id: 'p1', img: 'i1', name: 'A', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 }, { id: 'p2', img: 'i9', iw: 10, ih: 10, plane: pl({}), cx: 0, cy: 0, width: 1, angle: 0 }],
  refpicData: [{ id: 'i1', data: DATA }],
});
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
