// The Node oracle for `asm_pattern` (asm-pattern.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `pattern_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_pattern_oracle.mjs /path/to/js-apps/partcraft/app/asm-pattern.js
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

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-pattern.js', import.meta.url));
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

const IDENT = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const tr = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const pt = (id, x, y) => ({ id, type: 'point', x, y });
const skLine = () => ({ entities: [pt('p1', 0, 0), pt('p2', 10, 0), { id: 'l1', type: 'line', p1: 'p1', p2: 'p2' }] });
const frame = () => ({ o: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], n: [0, 0, 1] });

const asmBase = () => ({
  seq: 20,
  parts: {
    p1: { name: 'Bolt', part: { name: 'Bolt', features: [] } },
    p2: { name: 'PathPart', part: { name: 'PathPart', features: [{ id: 'f1', name: 'Sketch1', type: 'sketch', sketch: skLine() }] } },
    p3: { name: 'Other', part: { name: 'Other', features: [] } },
  },
  instances: [
    { id: 'i1', part: 'p1', name: 'Bolt<1>', place: tr(5, 6, 7) },
    { id: 'i2', part: 'p2', name: 'PathPart<1>', place: tr(0, 0, 0) },
  ],
  joints: [],
});
const buildsPath = () => new Map([['p2', { frames: new Map([['f1', frame()]]) }]]);
const worldNorm = (asm, world) => ({
  world: [...world.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)),
  instances: asm.instances,
});
const tryErr = (f) => { try { return { ok: f() }; } catch (e) { return { err: e.message }; } };

const out = {};
out.helpers = {
  step: [K.stepOf({ angle: 360, count: 4 }), K.stepOf({ angle: 90, count: 4 }), K.stepOf({ angle: 180, count: 2 })],
  otherAxis: [K.otherAxis([1, 0, 0]), K.otherAxis([0, 1, 0]), K.otherAxis([0, 0, 1]), K.otherAxis([0, 0, 0]), K.otherAxis([-1, 0, 0])],
  rows: [K.rowsOf({ kind: 'linear', count2: 3 }), K.rowsOf({ kind: 'linear' }), K.rowsOf({ kind: 'circular', count2: 3 }), K.rowsOf({ kind: 'linear', count2: 1 })],
  grid: [K.gridTotal({ kind: 'linear', count: 3, count2: 2 }), K.gridTotal({ kind: 'linear', count: 4 }), K.gridTotal({ kind: 'circular', count: 5 })],
  cells: [
    K.cellsOf({ kind: 'linear', count: 3 }), K.cellsOf({ kind: 'linear', count: 3, count2: 2 }),
    K.cellsOf({ kind: 'linear', count: 3, count2: 2, skip: [2, 4] }), K.cellsOf({ kind: 'circular', count: 4 }),
  ],
  pathFit: [K.pathFit({ mode: 'equal', count: 5 }, 25, false), K.pathFit({ mode: 'spacing', count: 5, spacing: 10 }, 25, false), K.pathFit({ mode: 'spacing', count: 5, spacing: 10 }, 25, true)],
  matrix: [
    K.patternMatrix({ kind: 'linear', count: 3, dir: [1, 0, 0], spacing: 10 }, 0),
    K.patternMatrix({ kind: 'linear', count: 3, dir: [0, 1, 0], spacing: 10 }, 2),
    K.patternMatrix({ kind: 'linear', count: 3, dir: [1, 0, 0], spacing: 10, count2: 2, dir2: [0, 0, 1], spacing2: 20 }, 4),
    K.patternMatrix({ kind: 'circular', count: 4, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 360 }, 1),
    K.patternMatrix({ kind: 'circular', count: 4, axisPoint: [1, 2, 3], axisDir: [0, 0, 1], angle: 90 }, 3),
    K.patternMatrix({ kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'equal' }, 2),
  ],
};

const addLinear = () => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0], name: '' });
  return { p, asm };
};
out.addLinear = addLinear();

out.addGrid = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0], count2: 2, spacing2: 20, dir2: [0, 0, 1], skip: [4, 2, 2], name: 'Row grid' });
  return { p, asm };
})();

out.addCircular = (() => {
  const asm = asmBase();
  asm.instances[0].place = tr(10, 0, 0);
  const p = K.addPattern(asm, 'i1', { kind: 'circular', count: 4, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 360, name: '' });
  return { p, asm };
})();

out.addPath = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'equal', name: '' });
  return { p, asm };
})();

out.addErrors = (() => {
  const errs = [];
  const e = (f) => { try { f(); errs.push('ok'); } catch (ex) { errs.push(ex.message); } };
  e(() => K.addPattern(asmBase(), 'i9', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }));
  e(() => { const a = asmBase(); K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); });
  e(() => { const a = asmBase(); K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.addPattern(a, a.patterns[0].copies[0], { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); });
  e(() => { const a = asmBase(); a.instances.push({ id: 'i3', part: 'p1', name: 'M', place: IDENT, mir: 'm1' }); K.addPattern(a, 'i3', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); });
  e(() => { const a = asmBase(); a.instances.push({ id: 'i3', part: 'p1', name: 'H', place: IDENT, hs: 'h1' }); K.addPattern(a, 'i3', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); });
  e(() => { const a = asmBase(); a.instances.push({ id: 'i3', part: 'p1', name: 'S', place: IDENT, sub: 'g1' }); K.addPattern(a, 'i3', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); });
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'linear', count: 1, spacing: 1, dir: [1, 0, 0] }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'spiral', count: 2 }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [0, 0, 0] }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'linear', count: 2, spacing: 0, dir: [1, 0, 0] }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0], count2: 2, spacing2: 5, dir2: [2, 0, 0] }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0], skip: [1] }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'circular', count: 3, axisPoint: [5, 6, 7], axisDir: [0, 0, 1], angle: 360 }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'circular', count: 3, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 0 }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'circular', count: 3, axisPoint: [0, 0, 0], axisDir: [0, 0, 0], angle: 90 }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'path', count: 3, path: null, mode: 'equal' }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'path', count: 3, path: { inst: 'i1', sketch: 'f1' }, mode: 'equal' }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'path', count: 3, path: { inst: 'i9', sketch: 'f1' }, mode: 'equal' }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'spacing', spacing: 0 }));
  e(() => K.addPattern(asmBase(), 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'odd' }));
  return errs;
})();

out.editLinear = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'linear', count: 2, spacing: 10, dir: [1, 0, 0], name: 'First' });
  const e = K.editPattern(asm, p.id, { count: 4, spacing: 5, name: 'Longer' });
  return { e, asm };
})();

out.editGrid = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0], count2: 2, spacing2: 20, dir2: [0, 0, 1], skip: [4], name: 'Grid' });
  const e = K.editPattern(asm, p.id, { count: 2, spacing: 8, skip: [] });
  return { e, asm };
})();

out.editDropCount2 = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0], count2: 2, spacing2: 20, dir2: [0, 0, 1], name: 'Grid' });
  const e = K.editPattern(asm, p.id, { count2: 1 });
  return { e, asm };
})();

out.editErrors = (() => {
  const errs = [];
  const e = (f) => { try { f(); errs.push('ok'); } catch (ex) { errs.push(ex.message); } };
  e(() => K.editPattern(asmBase(), 'a99', { count: 3 }));
  e(() => { const a = asmBase(); const p = K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.editPattern(a, p.id, { name: '' }); });
  e(() => { const a = asmBase(); const p = K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.editPattern(a, p.id, { name: '  ' }); });
  e(() => { const a = asmBase(); const p = K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.editPattern(a, p.id, { count: 1 }); });
  e(() => { const a = asmBase(); const p = K.addPattern(a, 'i1', { kind: 'linear', count: 2, spacing: 1, dir: [1, 0, 0] }); K.editPattern(a, p.id, { skip: [1] }); });
  return errs;
})();

const addPatternCopy = (asm, opts) => K.addPattern(asm, 'i1', opts);

out.breakDelete = (() => {
  const a1 = asmBase();
  const p1 = K.addPattern(a1, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0] });
  const broken = K.breakPattern(a1, p1.id);
  const a2 = asmBase();
  const p2 = K.addPattern(a2, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0] });
  K.deletePattern(a2, p2.id);
  return { broken, a1, a2 };
})();

out.drops = (() => {
  const lines = [];
  const src = asmBase(); const ps = addPatternCopy(src, { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0] });
  lines.push({ got: K.patternDrop(src, 'i1'), asm: src });
  const one = asmBase(); const po = addPatternCopy(one, { kind: 'linear', count: 4, spacing: 10, dir: [1, 0, 0] });
  lines.push({ got: K.patternDrop(one, po.copies[1]), asm: one });
  const grid = asmBase(); const pg = addPatternCopy(grid, { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0], count2: 2, spacing2: 20, dir2: [0, 0, 1] });
  lines.push({ got: K.patternDrop(grid, pg.copies[2]), asm: grid });
  const circ = asmBase(); const pc = addPatternCopy(circ, { kind: 'circular', count: 4, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 360 });
  lines.push({ got: K.patternDrop(circ, pc.copies[0]), asm: circ });
  const pathS = asmBase(); const pp = addPatternCopy(pathS, { kind: 'path', count: 4, path: { inst: 'i2', sketch: 'f1' }, mode: 'spacing', spacing: 5 });
  lines.push({ got: K.patternDrop(pathS, pp.copies[0]), asm: pathS });
  const pathE = asmBase(); const pe = addPatternCopy(pathE, { kind: 'path', count: 2, path: { inst: 'i2', sketch: 'f1' }, mode: 'equal' });
  lines.push({ got: K.patternDrop(pathE, pe.copies[0]), asm: pathE });
  return lines;
})();

out.place = (() => {
  const asm = asmBase();
  asm.instances[1].place = tr(20, 0, 0);
  K.addPattern(asm, 'i1', { kind: 'linear', count: 3, spacing: 10, dir: [1, 0, 0] });
  K.addPattern(asm, 'i2', { kind: 'circular', count: 3, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 180 });
  const world = new Map([['i1', tr(1, 2, 3)], ['i2', tr(20, 0, 0)]]);
  K.placePatterns(asm, world, null);
  return worldNorm(asm, world);
})();

out.placePath = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'equal', turn: true, reverse: false, name: 'Along' });
  const world = new Map([['i1', tr(5, 0, 0)], ['i2', tr(0, 0, 0)]]);
  K.placePatterns(asm, world, buildsPath());
  return { p, norm: worldNorm(asm, world) };
})();

out.placePathPlain = (() => {
  const asm = asmBase();
  K.addPattern(asm, 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'spacing', spacing: 6, turn: false, reverse: true });
  const world = new Map([['i1', tr(5, 0, 0)], ['i2', tr(0, 0, 0)]]);
  K.placePatterns(asm, world, buildsPath());
  return worldNorm(asm, world);
})();

out.placePathGone = (() => {
  const asm = asmBase();
  K.addPattern(asm, 'i1', { kind: 'path', count: 3, path: { inst: 'i2', sketch: 'f1' }, mode: 'equal' });
  asm.instances[2].place = tr(100, 0, 0);
  const world = new Map([['i1', tr(5, 0, 0)], ['i2', tr(0, 0, 0)]]);
  K.placePatterns(asm, world, null);
  return worldNorm(asm, world);
})();

out.syncPath = (() => {
  const asm = asmBase();
  const p = K.addPattern(asm, 'i1', { kind: 'path', count: 5, path: { inst: 'i2', sketch: 'f1' }, mode: 'spacing', spacing: 10 });
  const world = new Map([['i1', tr(5, 0, 0)], ['i2', tr(0, 0, 0)]]);
  const first = K.syncPathPatterns(asm, buildsPath(), world);
  const second = K.syncPathPatterns(asm, buildsPath(), world);
  return { first, second, p, asm };
})();

const takeOf = () => {
  const ids = new Set();
  const take = (id, re) => { if (typeof id !== 'string' || !re.test(id) || ids.has(id)) throw new Error('bad id'); ids.add(id); return id; };
  return take;
};
out.read = (() => {
  const asm = {
    seq: 30,
    parts: { p1: { name: 'Bolt', part: { name: 'Bolt', features: [] } }, p2: { name: 'PathPart', part: { name: 'PathPart', features: [] } } },
    instances: [
      { id: 'i1', part: 'p1', name: 'A', place: IDENT }, { id: 'i2', part: 'p1', name: 'B', place: IDENT }, { id: 'i3', part: 'p1', name: 'C', place: IDENT },
      { id: 'i4', part: 'p1', name: 'D', place: IDENT }, { id: 'i5', part: 'p1', name: 'E', place: IDENT }, { id: 'i6', part: 'p1', name: 'F', place: IDENT },
      { id: 'i7', part: 'p1', name: 'G', place: IDENT }, { id: 'i8', part: 'p2', name: 'Path', place: IDENT }, { id: 'i9', part: 'p1', name: 'H', place: IDENT },
      { id: 'i10', part: 'p1', name: 'Plain', place: IDENT, pat: 'gone' },
    ],
  };
  const notes = { dropped: 0 };
  const raw = [
    { id: 'a1', name: 'Line', source: 'i1', kind: 'linear', count: 3, dir: [1, 0, 0], spacing: 10, copies: ['i2', 'i3'] },
    { id: 'a2', name: '', source: 'i4', kind: 'circular', count: 3, axisPoint: [0, 0, 0], axisDir: [0, 0, 1], angle: 360, copies: ['i5', 'i6'] },
    { id: 'a3', name: 'Path', source: 'i7', kind: 'path', count: 2, path: { inst: 'i8', sketch: 'f1' }, mode: 'equal', spacing: 50, turn: true, reverse: false, copies: ['i9'] },
    { id: 'a4', kind: 'helix', copies: [] },
  ];
  const pts = K.readPatterns(raw, asm, takeOf(), notes);
  return { pts, notes, asm, isCopy: asm.instances.map((i) => [i.id, K.isCopy(asm, i.id)]), of: [K.patternOf(asm, 'i1'), K.patternOf(asm, 'i2'), K.patternOf(asm, 'i10')], qty: K.patternQty(asm, 'p1') };
})();

out.readErrors = (() => {
  const errs = [];
  const baseAsm = () => ({
    seq: 30,
    parts: { p1: { name: 'B', part: { name: 'B', features: [] } }, p2: { name: 'Q', part: { name: 'Q', features: [] } } },
    instances: [
      { id: 'i1', part: 'p1', name: 'A', place: IDENT }, { id: 'i2', part: 'p1', name: 'B', place: IDENT },
      { id: 'i3', part: 'p2', name: 'Q', place: IDENT }, { id: 'i4', part: 'p1', name: 'D', place: IDENT, sub: 'g1' },
    ],
  });
  const e = (raw) => { const asm = baseAsm(); const notes = { dropped: 0 }; try { K.readPatterns(raw, asm, takeOf(), notes); errs.push('ok'); } catch (ex) { errs.push(ex.message + '|dropped=' + notes.dropped); } };
  e(null);
  e({});
  e([1]);
  e([null]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: [] }]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 3, dir: [1, 0, 0], spacing: 1, copies: ['i2'] }]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i2', 'i3'] }]);
  e([{ id: 'a1', source: 'i9', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i2'] }]);
  e([{ id: 'a1', source: 'i4', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i2'] }]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i2'] }, { id: 'a2', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i3'] }]);
  e([{ id: 'x1', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i2'] }]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 2, dir: [0, 0, 0], spacing: 1, copies: ['i2'] }]);
  e([{ id: 'a1', source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: ['i1'] }]);
  e(Array.from({ length: 201 }, (_, n) => ({ id: 'a' + (n + 1), source: 'i1', kind: 'linear', count: 2, dir: [1, 0, 0], spacing: 1, copies: [] })));
  return errs;
})();

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
