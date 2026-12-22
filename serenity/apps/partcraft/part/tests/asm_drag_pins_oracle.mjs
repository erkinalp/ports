// The Node oracle for `asm_drag` (asm-drag-solve.js readPins, isPinned, setPinned, pathJoints): prints the FNV-1a 64
// hash of each case the Rust test `drag_pins_match_the_js_under_node` compares.
//   node tests/asm_drag_pins_oracle.mjs /path/to/js-apps/partcraft/app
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
const D = await import(new URL('asm-drag-solve.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const out = {};
out.consts = { DRAG_TOL: D.DRAG_TOL, DRAG_MAX_ITER: D.DRAG_MAX_ITER, DRAG_MAX_MS: D.DRAG_MAX_MS };
const jids = new Set(['j1', 'j2']);
out.readPins = [
  D.readPins(null, jids), D.readPins({}, jids), D.readPins([], jids),
  D.readPins(['j1', 'j2', 'j1', 'j9', 5, null, 'j2'], jids), D.readPins(['j1'], new Set()),
];
out.pinned = (() => {
  const p = { id: 'a' };
  const was0 = D.isPinned(p, 'j1');
  D.setPinned(p, 'j1', true);
  const p1 = clone(p);
  const was1 = D.isPinned(p, 'j1');
  D.setPinned(p, 'j1', true);
  const p2 = clone(p);
  D.setPinned(p, 'j2', true);
  const p3 = clone(p);
  D.setPinned(p, 'j1', false);
  const p4 = clone(p);
  D.setPinned(p, 'j2', false);
  const p5 = clone(p);
  const emptyPin = { pins: [] };
  D.setPinned(emptyPin, 'j1', false);
  const p6 = clone(emptyPin);
  const p7 = { pins: ['j1'] };
  D.setPinned(p7, 'j1', true);
  return { was0, was1, p1, p2, p3, p4, p5, p6, p7 };
})();
const asm = {
  parts: { p1: { name: 'A', part: { name: 'A', features: [] } }, p2: { name: 'B', part: { name: 'B', features: [] } } },
  instances: [
    { id: 'i1', part: 'p1', name: 'A<1>', place: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] },
    { id: 'i2', part: 'p2', name: 'B<1>', place: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] },
    { id: 'i3', part: 'p2', name: 'B<2>', place: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] },
    { id: 'i4', part: 'p2', name: 'B<3>', place: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] },
  ],
  joints: [
    { id: 'j1', type: 'revolute', name: 'J1', a: { inst: 'i1', plane: { kind: 'base', name: 'top' } }, b: { inst: 'i2', plane: { kind: 'base', name: 'top' } }, angle: 0 },
    { id: 'j2', type: 'revolute', name: 'J2', a: { inst: 'i2', plane: { kind: 'base', name: 'top' } }, b: { inst: 'i3', plane: { kind: 'base', name: 'top' } }, angle: 0 },
    { id: 'j3', type: 'revolute', name: 'J3', a: { inst: 'i1', plane: { kind: 'base', name: 'top' } }, b: { inst: 'i3', plane: { kind: 'base', name: 'top' } }, angle: 0 },
  ],
  seq: 20,
};
const builds = new Map();
const ident = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const world = new Map([['i1', ident], ['i2', ident], ['i3', ident], ['i4', ident]]);
const pj = (inst) => { const r = D.pathJoints(asm, builds, world, inst); return r === null ? null : r.map((j) => (j ? j.id : null)); };
out.paths = [pj('i1'), pj('i2'), pj('i3'), pj('i4'), pj('i9'), (() => { const empty = { parts: {}, instances: [], joints: [], seq: 1 }; const r = D.pathJoints(empty, new Map(), new Map(), 'i1'); return r === null ? null : r; })()];
out.asm = asm;
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
