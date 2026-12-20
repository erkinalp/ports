// The Node oracle for `asm_path` (asm-path.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `path_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_path_oracle.mjs /path/to/js-apps/partcraft/app/asm-path.js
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

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-path.js', import.meta.url));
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

const pt = (id, x, y) => ({ id, type: 'point', x, y });
const line = (id, p1, p2) => ({ id, type: 'line', p1, p2 });
const skLine = () => ({ entities: [pt('p1', 0, 0), pt('p2', 10, 0), line('l1', 'p1', 'p2')] });
const skPoly = () => ({ entities: [pt('p1', 0, 0), pt('p2', 10, 0), pt('p3', 10, 5), line('l1', 'p1', 'p2'), line('l2', 'p2', 'p3')] });
const skSquare = () => ({
  entities: [
    pt('p1', 0, 0), pt('p2', 10, 0), pt('p3', 10, 10), pt('p4', 0, 10),
    line('l1', 'p1', 'p2'), line('l2', 'p2', 'p3'), line('l3', 'p3', 'p4'), line('l4', 'p4', 'p1'),
  ],
});
const skCircle = () => ({ entities: [pt('c', 2, 3), { id: 'c1', type: 'circle', c: 'c', r: 4 }] });
const skArc = () => ({ entities: [pt('c', 0, 0), pt('s', 5, 0), pt('e', 0, 5), { id: 'a1', type: 'arc', c: 'c', s: 's', e: 'e' }] });
const skArcLine = () => ({
  entities: [
    pt('c', 0, 0), pt('s', 5, 0), pt('e', 0, 5),
    { id: 'a1', type: 'arc', c: 'c', s: 's', e: 'e' }, line('l1', 'e', 's'),
  ],
});
const skSpline = () => ({
  entities: [
    pt('p1', 0, 0), pt('p2', 2, 5), pt('p3', 8, 5), pt('p4', 10, 0),
    { id: 's1', type: 'spline', kind: 'control', deg: 3, pts: ['p1', 'p2', 'p3', 'p4'], closed: false },
  ],
});
const skEmpty = () => ({ entities: [pt('p1', 0, 0)] });
const skTwoRuns = () => ({ entities: [pt('p1', 0, 0), pt('p2', 5, 0), pt('p3', 0, 5), pt('p4', 5, 5), line('l1', 'p1', 'p2'), line('l2', 'p3', 'p4')] });
const skZero = () => ({ entities: [pt('p1', 1, 1), pt('p2', 1, 1), line('l1', 'p1', 'p2')] });

const sampleCurve = (sk, ss) => {
  const r = K.curveOf(sk);
  if (r.error) return { error: r.error };
  return { L: r.L, closed: r.closed, samples: ss.map((s) => { const q = r.at(s); return { s, p: q.p, t: q.t }; }) };
};
const samples = [-2, 0, 0.5, 3.5, 10, 15, 20];
const out = {};
out.curves = [
  sampleCurve(skLine(), samples),
  sampleCurve(skPoly(), samples),
  sampleCurve(skSquare(), samples),
  sampleCurve(skCircle(), samples),
  sampleCurve(skArc(), samples),
  sampleCurve(skArcLine(), samples),
  sampleCurve(skSpline(), [-1, 0, 0.25, 0.5, 0.75, 1, 1.5]),
];
out.errors = [K.curveOf(skEmpty()).error, K.curveOf(skTwoRuns()).error, K.curveOf(skZero()).error];

// worldPath: a part with a sketch feature, a frame per sketch and a placed instance
const IDENT = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const tr = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const rotZ90 = (x, y, z) => [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const frame = (ox = 0, oy = 0, oz = 0) => ({ o: [ox, oy, oz], x: [1, 0, 0], y: [0, 1, 0], n: [0, 0, 1] });
const asmWp = {
  parts: {
    p1: { name: 'Bracket', part: { features: [{ id: 'f1', name: 'Sketch1', type: 'sketch', sketch: skPoly() }] } },
    p2: { name: 'Plain', part: { features: [{ id: 'f2', name: 'Sketch2', type: 'sketch', sketch: skCircle() }] } },
  },
  instances: [
    { id: 'i1', part: 'p1', name: 'Bracket<1>', place: IDENT },
    { id: 'i2', part: 'p2', name: 'Plain<1>', place: tr(20, 0, 0) },
  ],
};
const buildsWp = new Map([
  ['p1', { frames: new Map([['f1', frame(1, 2, 3)]]) }],
  ['p2', { frames: new Map([['f2', frame(0, 0, 0)]]) }],
]);
const worldWp = new Map([['i1', rotZ90(5, 6, 7)]]);
const sampleWp = (asm, builds, world, ref, ss) => {
  const r = K.worldPath(asm, builds, world, ref);
  if (!r) return null;
  return { L: r.L, closed: r.closed, n: r.n, samples: ss.map((s) => { const q = r.at(s); return { s, p: q.p, t: q.t }; }) };
};
out.worldPath = [
  sampleWp(asmWp, buildsWp, worldWp, { inst: 'i1', sketch: 'f1' }, [-1, 0, 2.5, 7, 15, 20]),
  sampleWp(asmWp, buildsWp, null, { inst: 'i2', sketch: 'f2' }, [0, Math.PI, 2 * Math.PI, 25]),
  sampleWp(asmWp, buildsWp, worldWp, { inst: 'i2', sketch: 'f2' }, [0, 3]),
  sampleWp(asmWp, buildsWp, worldWp, { inst: 'i1', sketch: 'f2' }, [0]),
  sampleWp(asmWp, buildsWp, worldWp, { inst: 'i9', sketch: 'f1' }, [0]),
  sampleWp(asmWp, new Map(), worldWp, { inst: 'i1', sketch: 'f1' }, [0]),
  sampleWp(asmWp, buildsWp, worldWp, null, [0]),
];
out.worldPathNulls = [
  K.worldPath(asmWp, new Map(), worldWp, { inst: 'i1', sketch: 'f1' }),
  K.worldPath(asmWp, buildsWp, worldWp, { inst: 'i9', sketch: 'f1' }),
  K.worldPath(asmWp, buildsWp, worldWp, null),
];

// pathChoices: one part with several sketches (unused, used by an extrude profile, suppressed, bad curve, no frame), two instances
const asmPc = {
  parts: {
    p1: {
      name: 'Bracket',
      part: {
        features: [
          { id: 'f1', name: 'Sketch1', type: 'sketch', sketch: skPoly() },
          { id: 'f2', name: 'Sketch2', type: 'sketch', sketch: skSquare() },
          { id: 'f3', name: 'Sketch3', type: 'sketch', sketch: skCircle() },
          { id: 'f4', name: 'Sketch4', type: 'sketch', sketch: skLine(), suppressed: true },
          { id: 'f5', name: 'Sketch5', type: 'sketch', sketch: skTwoRuns() },
          { id: 'f6', name: 'Sketch6', type: 'sketch', sketch: skLine() },
          { id: 'g1', name: 'Extrude1', type: 'extrude', profile: 'f1' },
        ],
      },
    },
    p2: { name: 'Plain', part: { features: [{ id: 'f7', name: 'Sketch7', type: 'sketch', sketch: skArc() }] } },
  },
  instances: [
    { id: 'i1', part: 'p1', name: 'Bracket<1>', place: IDENT },
    { id: 'i2', part: 'p2', name: 'Plain<1>', place: IDENT, pat: 'a1' },
    { id: 'i3', part: 'p2', name: 'Plain<2>', place: IDENT },
  ],
};
const buildsPc = new Map([
  ['p1', { frames: new Map([['f1', frame()], ['f2', frame()], ['f3', frame()], ['f4', frame()], ['f5', frame()]]) }],
  ['p2', { frames: new Map([['f7', frame()]]) }],
]);
out.pathChoices = K.pathChoices(asmPc, buildsPc, new Set());
out.pathChoicesSkip = K.pathChoices(asmPc, buildsPc, new Set(['i3']));
out.pathChoicesNullBuild = K.pathChoices(asmPc, null, new Set());

out.fitCount = [
  K.fitCount(100, 10, false), K.fitCount(100, 10, true), K.fitCount(100, 7, false), K.fitCount(100, 7, true),
  K.fitCount(0, 5, false), K.fitCount(0, 5, true), K.fitCount(50, 50, false), K.fitCount(50, 50, true),
];
const vec = (x, y, z) => [x, y, z];
out.turnBetween = [
  K.turnBetween(vec(0, 0, 1), vec(1, 0, 0), vec(0, 1, 0)),
  K.turnBetween(vec(0, 0, 1), vec(0, 1, 0), vec(1, 0, 0)),
  K.turnBetween(vec(0, 0, 1), vec(1, 0, 0), vec(-1, 0, 0)),
  K.turnBetween(vec(1, 0, 0), vec(0, 1, 0), vec(0, 0, 1)),
  K.turnBetween(vec(0, 1, 0), vec(1, 0, 0), vec(0, 0, -1)),
];

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
