// The Node oracle for `asm_rest` (assembly.js restOf / restProblem / readRest / readRestSafe / restProblems /
// awayFromRest and asm-rest.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `rest_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_rest_oracle.mjs /path/to/js-apps/partcraft/app/asm-rest.js
// assembly.js imports part.js, which imports the add-on bodies module that is not in the read-only app copy; a module
// loader hook answers that one missing relative import with inert stubs so the rest functions load unchanged.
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

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-rest.js', import.meta.url));
const appDir = new URL('./', pathToFileURL(jsArg));
const A = await import(new URL('assembly.js', appDir).href);
const R = await import(pathToFileURL(jsArg).href);
// The page embeds its catalog; here we hand i18n.js the app's own English catalog file so `t()` matches the Rust catalog.
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const out = {};
const rev = (extra) => ({ id: 'j1', name: 'Hinge', type: 'revolute', a: { inst: 'i1' }, b: { inst: 'i2' }, angle: 30, limits: { min: -90, max: 90 }, ...extra });

out.restOf = [
  A.restOf(rev({ rest: { angle: 10 } })),
  A.restOf(rev({ rest: { angle: 10 } }), 'offset'),
  A.restOf({ type: 'cylindrical', rest: { angle: 5, offset: 2 } }),
  A.restOf({ type: 'cylindrical', rest: { angle: 5, offset: 2 } }, 'offset'),
  A.restOf({ type: 'planar', rest: { angle: 1, dx: 2 } }),
  A.restOf({ type: 'rigid', rest: { angle: 1 } }),
  A.restOf({ type: 'unknown', rest: { angle: 1 } }),
  A.restOf({ type: 'revolute', rest: { angle: '5' } }),
  A.restOf({ type: 'revolute' }),
];

const rp = (j, k = 'angle') => A.restProblem(j, k);
out.restProblem = [
  rp(rev({ rest: { angle: 10 } })),
  rp(rev({ rest: { angle: 90.0000000005 } })),
  rp(rev({ rest: { angle: 90.00001 } })),
  rp(rev({ rest: { angle: -100 } })),
  rp({ type: 'revolute', rest: { angle: 10 } }),
  rp({ type: 'revolute' }),
  rp(rev({ rest: { offset: 3 } }), 'offset'),
  rp({ type: 'cylindrical', limits: { angle: { min: 0, max: 90 }, offset: { min: -5, max: 5 } }, rest: { angle: 95, offset: 2 } }),
  rp({ type: 'cylindrical', limits: { min: 0, max: 90 }, rest: { angle: 95 } }),
  rp({ type: 'cylindrical', limits: { min: 0, max: 90 }, rest: { angle: 95, offset: 95 } }, 'offset'),
  rp({ type: 'revolute', limits: { min: -1, max: 1 }, rest: { angle: 1.5 } }),
  rp({ type: 'planar', limits: { dx: { min: -5, max: 5 } }, rest: { dx: 6 } }, 'dx'),
];

const rr = (r, t, limits) => {
  try {
    return { ok: A.readRest(r, t, limits) };
  } catch (e) {
    return { err: e.message };
  }
};
out.readRest = [
  rr({ angle: 10 }, 'revolute'),
  rr({ angle: 10, offset: 2 }, 'cylindrical'),
  rr({ angle: 10 }, 'cylindrical'),
  rr({}, 'revolute'),
  rr(null, 'revolute'),
  rr([1], 'revolute'),
  rr('x', 'revolute'),
  rr({ angle: '10' }, 'revolute'),
  rr({ angle: 1e9 }, 'revolute'),
  rr({ angle: 3601 }, 'revolute'),
  rr({ angle: 3600 }, 'revolute'),
  rr({ offset: 1e6 }, 'slider'),
  rr({ offset: 1000001 }, 'slider'),
  rr({ offset: 5 }, 'revolute'),
  rr({ angle: 10 }, 'unknown'),
  rr({ angle: 10 }, 'revolute', { min: -90, max: 90 }),
  rr({ angle: 100 }, 'revolute', { min: -90, max: 90 }),
  rr({ angle: 10, offset: 2 }, 'cylindrical', { angle: { min: 0, max: 20 }, offset: { min: 0, max: 5 } }),
  rr({ angle: 25, offset: 2 }, 'cylindrical', { angle: { min: 0, max: 20 }, offset: { min: 0, max: 5 } }),
];
out.readRestSafe = [
  A.readRestSafe({ angle: 10 }, 'revolute'),
  A.readRestSafe({ angle: 100 }, 'revolute', { min: -90, max: 90 }),
  A.readRestSafe(null, 'revolute'),
  A.readRestSafe({}, 'revolute'),
];

const asm = {
  joints: [
    { id: 'j1', name: 'Hinge', type: 'revolute', angle: 30, limits: { min: -90, max: 90 }, rest: { angle: 10 } },
    { id: 'j2', name: 'Slide', type: 'slider', offset: 5, limits: { min: 0, max: 100 }, rest: { offset: 0 }, restReturn: true },
    { id: 'j3', name: 'Cyl', type: 'cylindrical', angle: 20, offset: 3, limits: { angle: { min: -90, max: 90 }, offset: { min: -10, max: 10 } }, rest: { angle: 10, offset: 2 }, restReturn: true },
    { id: 'j4', name: 'Bad', type: 'revolute', angle: 50, limits: { min: -90, max: 90 }, rest: { angle: 100 } },
    { id: 'j5', name: 'AtRest', type: 'revolute', angle: 10, limits: { min: -90, max: 90 }, rest: { angle: 10 }, restReturn: true },
    { id: 'j6', name: 'Dot', type: 'planar', dx: 2, dy: 1, angle: 15, limits: { dx: { min: -5, max: 5 }, dy: { min: -5, max: 5 } }, rest: { dx: 1, dy: 1, angle: 15 }, restReturn: true },
    { id: 'j7', name: 'BadRet', type: 'revolute', angle: 30, limits: { min: -90, max: 90 }, rest: { angle: 100 }, restReturn: true },
  ],
};

out.restProblems = A.restProblems(asm);
out.awayFromRest = [
  A.awayFromRest(rev({ rest: { angle: 10 }, angle: 30 })),
  A.awayFromRest(rev({ rest: { angle: 10 }, angle: 10.0000005 })),
  A.awayFromRest(rev({ rest: { angle: 10 }, angle: 10.000002 })),
  A.awayFromRest(rev({ rest: { angle: 10 }, angle: 200 })),
  A.awayFromRest(rev({ angle: 30 })),
  A.awayFromRest({ type: 'cylindrical', angle: 30, offset: 5, rest: { angle: 10, offset: 5 }, limits: { min: -90, max: 90 } }),
  A.awayFromRest({ type: 'ball', angle: 1, tiltX: 2, tiltY: 3, rest: { tiltY: 0, tiltX: 2 } }),
  A.awayFromRest({ type: 'rigid', rest: {} }),
];
out.restTargets = R.restTargets(asm, {});
out.restTargetsIds = R.restTargets(asm, { ids: ['j1', 'j3'] });
out.restTargetsEmptyIds = R.restTargets(asm, { ids: [] });
const skipKeys = new Set(['j1.angle', 'j3.offset']);
out.restTargetsSkip = R.restTargets(asm, { skip: (jid, key) => skipKeys.has(jid + '.' + key) });

const before = new Map([
  ['j1', { angle: 15 }],
  ['j2', { offset: 0 }],
  ['j3', { angle: 15, offset: 2 }],
  ['j4', { angle: 50 }],
  ['j5', { angle: 10 }],
  ['j6', { dx: 1, dy: 0, angle: 15 }],
  ['j7', { angle: 30 }],
]);
out.dragReturns = R.dragReturns(asm, before);
out.dragReturnsSkip = R.dragReturns(asm, before, { skip: (jid, key) => skipKeys.has(jid + '.' + key) });
out.dragReturnsNone = R.dragReturns(asm, new Map([['j2', { offset: 5 }]]));

const asmCopy = JSON.parse(JSON.stringify(asm));
const targets = R.restTargets(asmCopy, {});
const n = R.applyTargets(asmCopy, [...targets, { joint: 'nope', key: 'angle', value: 1 }]);
const nEmpty = R.applyTargets(asmCopy, []);
out.apply = { n, nEmpty, joints: asmCopy.joints };
out.awayCount = R.awayCount(asm);
out.awayCountEmpty = R.awayCount({ joints: [] });

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
