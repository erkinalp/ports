// The Node oracle for `asm_mirror` (asm-mirror.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `mirror_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_mirror_oracle.mjs /path/to/js-apps/partcraft/app/asm-mirror.js
import { register } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { readFileSync } from 'node:fs';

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

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-mirror.js', import.meta.url));
const appDir = new URL('./', pathToFileURL(jsArg));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const K = await import(pathToFileURL(jsArg).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const CUBE_POS = [0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 1, 1, 1, 0, 1, 1];
const CUBE_IDX = [0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
const cube = (w, d, h) => ({
  mesh: { positions: CUBE_POS.map((v, i) => (i % 3 === 0 ? v * w : i % 3 === 1 ? v * d : v * h)), indices: CUBE_IDX.slice() },
});
const tetra = () => ({ mesh: { positions: [0, 0, 0, 5, 0, 0, 0, 3, 0, 0, 0, 2], indices: [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3] } });

const IDENT = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const tr = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const rotZ90 = (x, y, z) => [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const asmBase = () => ({
  seq: 10,
  parts: {
    p1: { name: 'Bolt', part: { name: 'Bolt', features: [{ id: 'f1', name: 'Sketch1', type: 'sketch' }] }, material: { kind: 'steel' } },
    p2: { name: 'Base', part: { name: 'Base', features: [] } },
  },
  instances: [
    { id: 'i1', part: 'p1', name: 'Bolt<1>', place: tr(5, 6, 7), color: '#ff0000' },
    { id: 'i2', part: 'p2', name: 'Base<1>', place: tr(20, 0, 0) },
  ],
  mirrors: [],
  joints: [],
});
const worldNorm = (asm, world) => ({
  world: [...world.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)),
  instances: asm.instances,
});
const tryOk = (f) => { try { const v = f(); return { ok: v }; } catch (e) { return { err: e.message }; } };
const tryErr = (f) => { try { f(); return 'ok'; } catch (e) { return e.message; } };

const out = {};
out.helpers = {
  det: [K.det3(IDENT), K.det3([-1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])],
  mirrorPlace: [
    K.mirrorPlace({ mode: 'hand' }, tr(10, 0, 0), { o: [0, 0, 0], n: [1, 0, 0] }),
    K.mirrorPlace({ mode: 'hand' }, rotZ90(5, 6, 7), { o: [1, 0, 0], n: [1, 0, 0] }),
    K.mirrorPlace({ mode: 'same', sym: { o: [0, 2, 0], n: [0, 1, 0] } }, tr(10, 0, 0), { o: [0, 0, 0], n: [1, 0, 0] }),
  ],
};
out.symmetryPlane = [
  K.symmetryPlane(cube(10, 20, 30)),
  K.symmetryPlane(cube(10, 10, 10)),
  K.symmetryPlane(tetra()),
  K.symmetryPlane({ mesh: { positions: [], indices: [] } }),
  K.symmetryPlane({ ...cube(10, 20, 30), faces: [{ type: 'plane', n: [0, 1, 0] }] }),
];

out.addHand = (() => {
  const asm = asmBase();
  const m = K.addMirror(asm, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' });
  return { m, asm };
})();

out.addSame = (() => {
  const asm = asmBase();
  const m = K.addMirror(asm, 'i2', { plane: { kind: 'base', axis: 'z', offset: 5 }, mode: 'same', sym: { o: [0, 0, 0], n: [1, 0, 0] } });
  return { m, asm };
})();

out.addErrors = [
  tryErr(() => K.addMirror(asmBase(), 'i9', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' })),
  tryErr(() => { const a = asmBase(); a.instances[0].pat = 'a1'; K.addMirror(a, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); }),
  tryErr(() => { const a = asmBase(); a.instances[1].sub = 'g1'; K.addMirror(a, 'i2', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); }),
  tryErr(() => { const a = asmBase(); a.parts.p1.part.mirrored = true; K.addMirror(a, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); }),
  tryErr(() => { const a = asmBase(); a.mirrors = Array.from({ length: 500 }, (_, n) => ({ id: 'm' + n })); K.addMirror(a, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); }),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'odd' })),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'same', sym: null })),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'base', axis: 'q', offset: 0 }, mode: 'hand' })),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'base', axis: 'x', offset: 1e10 }, mode: 'hand' })),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'face', inst: 'i2' }, mode: 'hand' })),
  tryErr(() => K.addMirror(asmBase(), 'i1', { plane: { kind: 'other' }, mode: 'hand' })),
  tryErr(() => { const a = asmBase(); K.addMirror(a, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); K.addMirror(a, a.instances[2].id, { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' }); }),
];

out.breakDelete = (() => {
  const a = asmBase();
  const m = K.addMirror(a, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' });
  const copyId = m.copy;
  const partId = a.instances.find((i) => i.id === copyId).part;
  const br = K.breakMirror(a, m.id);
  const a2 = asmBase();
  const m2 = K.addMirror(a2, 'i2', { plane: { kind: 'base', axis: 'y', offset: 0 }, mode: 'same', sym: { o: [0, 0, 0], n: [1, 0, 0] } });
  K.deleteMirror(a2, m2.id);
  const a3 = asmBase();
  const m3 = K.addMirror(a3, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' });
  const dropSource = K.mirrorDrop(a3, 'i1');
  const a4 = asmBase();
  const m4 = K.addMirror(a4, 'i2', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'same', sym: { o: [0, 0, 0], n: [1, 0, 0] } });
  const dropCopy = K.mirrorDrop(a4, m4.copy);
  return { br, partId, a, a2, a3, dropSource, a4, dropCopy, m, m2, m3, m4 };
})();

out.sets = (() => {
  const asm = asmBase();
  asm.subs = [{ id: 'g1', name: 'Pair', parent: '', ties: {}, root: 'i1', map: {} }];
  asm.instances[0].sub = 'g1';
  asm.instances[1].sub = 'g1';
  asm.instances.push({ id: 'i3', part: 'p1', name: 'Bolt<2>', place: tr(1, 0, 0), pat: 'a1' });
  asm.instances[2].sub = 'g1';
  const builds = new Map([['p1', cube(10, 10, 10)]]);
  const res = K.addMirrorSub(asm, 'g1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'auto', builds });
  const br = K.breakMirrorSet(asm, res.id);
  const asm2 = asmBase();
  asm2.subs = [{ id: 'g1', name: 'Pair', parent: '', ties: {}, root: 'i1', map: {} }];
  asm2.instances[0].sub = 'g1';
  const res2 = K.addMirrorSub(asm2, 'g1', { plane: { kind: 'base', axis: 'y', offset: 0 }, mode: 'hand' });
  K.deleteMirrorSet(asm2, res2.id);
  const errs = [
    tryErr(() => K.addMirrorSub(asmBase(), 'g9', { plane: { kind: 'base', axis: 'x', offset: 0 } })),
    tryErr(() => { const a = asmBase(); a.subs = [{ id: 'g1', name: 'Empty', parent: '', ties: {}, root: '', map: {} }]; K.addMirrorSub(a, 'g1', { plane: { kind: 'base', axis: 'x', offset: 0 } }); }),
    tryErr(() => K.breakMirrorSet(asmBase(), 'ms99')),
    tryErr(() => K.deleteMirrorSet(asmBase(), 'ms99')),
  ];
  return { res, br, asm, asm2, res2, errs };
})();

out.place = (() => {
  const asm = asmBase();
  K.addMirror(asm, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' });
  K.addMirror(asm, 'i2', { plane: { kind: 'base', axis: 'y', offset: 0 }, mode: 'same', sym: { o: [0, 0, 0], n: [1, 0, 0] } });
  const world = new Map([['i1', tr(5, 6, 7)], ['i2', tr(20, 0, 0)]]);
  const problems = [];
  K.placeMirrors(asm, world, null, problems);
  return { norm: worldNorm(asm, world), problems };
})();

out.placeSame = (() => {
  const asm = asmBase();
  K.addMirror(asm, 'i2', { plane: { kind: 'base', axis: 'y', offset: 3 }, mode: 'same', sym: { o: [9, 9, 9], n: [0, 0, 1] } });
  const world = new Map([['i2', tr(20, 0, 0)]]);
  const problems = [];
  K.placeMirrors(asm, world, new Map([['p2', cube(10, 20, 30)]]), problems);
  return { norm: worldNorm(asm, world), problems, mirrors: asm.mirrors };
})();

out.placeFace = (() => {
  const asm = asmBase();
  K.addMirror(asm, 'i1', { plane: { kind: 'face', inst: 'i2', plane: { kind: 'base', name: 'top' } }, mode: 'hand' });
  const world = new Map([['i1', tr(5, 6, 7)], ['i2', rotZ90(20, 0, 0)]]);
  const problems = [];
  K.placeMirrors(asm, world, new Map([['p2', {}]]), problems);
  return { norm: worldNorm(asm, world), problems };
})();

out.placeGone = (() => {
  const asm = asmBase();
  K.addMirror(asm, 'i1', { plane: { kind: 'face', inst: 'i2', plane: { kind: 'base', name: 'top' } }, mode: 'hand' });
  asm.mirrors[0].plane.inst = 'i9';
  const world = new Map([['i1', tr(5, 6, 7)]]);
  const problems = [];
  K.placeMirrors(asm, world, new Map([['p2', {}]]), problems);
  return { norm: worldNorm(asm, world), problems };
})();

out.sync = (() => {
  const asm = asmBase();
  const m = K.addMirror(asm, 'i1', { plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' });
  const handPid = asm.instances.find((i) => i.id === m.copy).part;
  const c1 = K.syncMirrors(asm);
  const c2 = K.syncMirrors(asm);
  asm.parts.p1.part.features.push({ id: 'f2', name: 'Extrude1', type: 'extrude' });
  asm.parts.p1.name = 'BoltNew';
  const c3 = K.syncMirrors(asm);
  asm.parts.p1.material = { kind: 'brass' };
  const c4 = K.syncMirrors(asm);
  return { c1, c2, c3, c4, handPid, asm };
})();

out.read = (() => {
  const mkAsm = () => ({
    seq: 30,
    parts: {
      p1: { name: 'Bolt', part: { name: 'Bolt', features: [] } },
      p2: { name: 'Bolt (mirrored)', part: { name: 'Bolt (mirrored)', features: [], mirrored: true }, handedOf: 'p1' },
      p3: { name: 'Base', part: { name: 'Base', features: [] } },
    },
    instances: [
      { id: 'i1', part: 'p1', name: 'Bolt<1>', place: IDENT }, { id: 'i2', part: 'p2', name: 'BoltM<1>', place: IDENT },
      { id: 'i3', part: 'p1', name: 'Bolt<2>', place: IDENT }, { id: 'i4', part: 'p1', name: 'Bolt<3>', place: IDENT },
      { id: 'i5', part: 'p1', name: 'Bolt<4>', place: IDENT }, { id: 'i6', part: 'p2', name: 'BoltM<2>', place: IDENT },
      { id: 'i7', part: 'p3', name: 'Base<1>', place: IDENT }, { id: 'i8', part: 'p1', name: 'Bolt<5>', place: IDENT, pat: 'a1' },
      { id: 'i9', part: 'p2', name: 'BoltM<3>', place: IDENT },
    ],
  });
  const asm = mkAsm();
  const ids = new Set();
  const take = (id, re) => { if (typeof id !== 'string' || !re.test(id) || ids.has(id)) throw new Error('bad id'); ids.add(id); return id; };
  const notes = { dropped: 0 };
  const raw = [
    { id: 'm1', source: 'i1', copy: 'i2', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
    { id: 'm2', source: 'i3', copy: 'i4', plane: { kind: 'base', axis: 'y', offset: 2 }, mode: 'same', sym: { o: [0, 0, 0], n: [0, 2, 0] } },
    { id: 'm3', source: 'i5', copy: 'i6', plane: { kind: 'face', inst: 'i7', plane: { kind: 'base', name: 'top' } }, mode: 'hand', set: 'ms5', sub: 'g5' },
    { id: 'm4', source: 'i1', copy: 'i9', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
    { id: 'm5', source: 'i8', copy: 'i9', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
    { id: 'm6', source: 'i9', copy: 'i9', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
    { id: 'm7', source: 'i1', copy: 'i2', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'odd' },
    { id: 'm8', source: 'i1', copy: 'i2', plane: { kind: 'bad' }, mode: 'hand' },
    { id: 'm9', source: 'i1', copy: 'i2', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'same' },
    { id: 'm10', source: 'i1', copy: 'i4', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
    { id: 'x1', source: 'i1', copy: 'i2', plane: { kind: 'base', axis: 'x', offset: 0 }, mode: 'hand' },
  ];
  const ms = K.readMirrors(raw, asm, take, notes);
  const asm2 = mkAsm();
  const nulls = [K.readMirrors(null, asm2, take), K.readMirrors({}, asm2, take)];
  return { ms, notes, asm, nulls, of: [K.mirrorOf(asm, 'i2'), K.mirrorOf(asm, 'i1'), K.mirrorOf(asm, 'i9')], set: K.mirrorSetOf(asm, 'ms5') };
})();

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
