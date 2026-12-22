// The Node oracle for threads.js print clearance and follow fields (`PRINT_CLEARANCE_MAX`, `goodPrintClearance`,
// `followers`, `holeFollowers`, `holeMade`, `madeSize`, `readHoleGap`, `syncClearance`, `setPrintClearance`) and the part
// reader (`printClearance`, `followClearance`, `followHole` / `holeGap`): prints the FNV-1a 64 hash of each case the Rust
// test `part_print_clearance_matches_the_js_under_node` compares.
//   node tests/asm_part_clearance_oracle.mjs /path/to/js-apps/partcraft/app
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
const TH = await import(new URL('threads.js', appDir).href);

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
const sk = { id: 'f1', type: 'sketch', name: 'S', plane: { kind: 'base', name: 'top' }, sketch: { entities: [], constraints: [] } };
const out = {};
out.consts = { PRINT_CLEARANCE_MAX: TH.PRINT_CLEARANCE_MAX, DEFAULT_CLEARANCE: TH.DEFAULT_CLEARANCE };
out.good = [0, 0.1, 2, 2.000001, -0.1, '0.1', null, true, 1.5, NaN, Infinity].map((v) => TH.goodPrintClearance(v));
const fHole = (extra) => ({ id: 'f2', type: 'hole', kind: 'simple', d: 5, depth: 10, holeGap: 0.2, followHole: true, ...extra });
out.holeMade = [
  fHole({}), fHole({ cboreD: 8, csinkD: 9, farD: 6, nutAF: 7 }), fHole({ holeGap: 0 }), fHole({ kind: 'tapped' }), fHole({ followHole: false }),
  fHole({ followHole: 'yes' }), fHole({ holeGap: -0.1 }), fHole({ holeGap: 0.0000001 }), fHole({ cboreD: '8', nutAF: null }),
].map((f) => TH.holeMade(f));
out.madeSize = [fHole({}), fHole({ holeGap: 0 }), fHole({ kind: 'tapped' }), fHole({ followHole: 1 }), fHole({ followHole: true, holeGap: 0.333 })].map((f) => TH.madeSize(f, 5));
const partF = () => ({ features: [
  { id: 'f1', type: 'block' },
  { id: 'f2', type: 'thread', followClearance: true, clearance: 0.3 },
  { id: 'f3', type: 'thread', followClearance: false },
  { id: 'f4', type: 'thread', followClearance: 1 },
  { id: 'f5', type: 'thread' },
  { id: 'f6', type: 'hole', kind: 'simple', followHole: true, holeGap: 0.1 },
  { id: 'f7', type: 'hole', kind: 'tapped', followHole: true, holeGap: 0.1 },
  { id: 'f8', type: 'hole', kind: 'simple', followHole: 1, holeGap: 0.1 },
  { id: 'f9', type: 'hole', kind: 'simple', followHole: true },
], params: null });
out.followers = (() => { const p = partF(); return [TH.followers(p).map((f) => f.id), TH.holeFollowers(p).map((f) => f.id)]; })();
out.followersLink = (() => {
  const p = partF(); p.params = { links: [{ target: 'f2.clearance', expr: 'x' }, { target: 'f4.clearance', expr: 'y' }] };
  return [TH.followers(p).map((f) => f.id), TH.followers({ features: [] }).map((f) => f.id), TH.followers({ features: [], params: {} }).map((f) => f.id)];
})();
out.readHoleGap = [
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true, holeGap: 0.2 }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true, holeGap: 0 }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true, holeGap: 2 }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true, holeGap: 2.01 }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true, holeGap: '0.2' }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: true }, g); return g; }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ followHole: false, holeGap: 5 }, g); return clone(g); }),
  tryIt(() => { const g = { name: 'H' }; TH.readHoleGap({ holeGap: 0.2 }, g); return clone(g); }),
];
out.sync = [
  (() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.syncClearance(p); return { n, p }; })(),
  (() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.syncClearance(p, 0.2); return { n, p }; })(),
  (() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.syncClearance(p, 0.2, 0); return { n, p }; })(),
  (() => { const p = { features: [...partF().features] }; const n = TH.syncClearance(p); return { n, p }; })(),
  (() => { const p = { printClearance: 0.4, features: [...partF().features], params: { links: [{ target: 'f2.clearance', expr: 'x' }] } }; const n = TH.syncClearance(p); return { n, p }; })(),
  (() => { const p = { printClearance: 0.4, features: [{ id: 'f2', type: 'thread', followClearance: true, clearance: 0.4 }, { id: 'f6', type: 'hole', kind: 'simple', followHole: true, holeGap: 0.4 }] }; const n = TH.syncClearance(p); return { n, p }; })(),
];
out.set = [
  tryIt(() => { const p = { features: [...partF().features] }; const n = TH.setPrintClearance(p, 0.5); return { n, p }; }),
  tryIt(() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.setPrintClearance(p, 0); return { n, p }; }),
  tryIt(() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.setPrintClearance(p, 2); return { n, p }; }),
  tryIt(() => { const p = { features: [...partF().features] }; const n = TH.setPrintClearance(p, 3); return { n, p }; }),
  tryIt(() => { const p = { features: [...partF().features] }; const n = TH.setPrintClearance(p, -0.1); return { n, p }; }),
  tryIt(() => { const p = { features: [...partF().features] }; const n = TH.setPrintClearance(p, null); return { n, p }; }),
  tryIt(() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.setPrintClearance(p, null); return { n, p }; }),
  tryIt(() => { const p = { printClearance: 0.4, features: [...partF().features] }; const n = TH.setPrintClearance(p, undefined); return { n, p }; }),
];
const hole = (extra) => ({ id: 'f2', type: 'hole', name: 'H', sketch: 'f1', kind: 'simple', d: 5, depth: 10, cboreD: 8, cboreDepth: 2, through: true, reverse: false, ...extra });
const thread = (extra) => ({ id: 'f3', type: 'thread', name: 'T', form: 'iso', size: 'M6', faces: [], clearance: 0.15, ...extra });
const R = (extra) => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk, hole({}), thread({})], ...extra });
out.partClear = [null, 0, 2, 2.1, -0.1, '0.5', 0.5, 0.5, 0.5].map((printClearance, i) => {
  const feats = [sk, hole({ followHole: true, holeGap: 0.2, modelled: true, clearance: 0.1, followClearance: true }), thread({ followClearance: true }), hole({ id: 'f4', followHole: true, holeGap: 0.1, kind: 'tapped' })];
  const extra = { features: feats, printClearance };
  if (i === 8) extra.errors = true;
  return tryIt(() => P.readPart({ format: 'partcraft', version: 2, name: 'P', ...extra }));
});
out.partLink = (() => {
  const feats = [sk, hole({ followHole: true, holeGap: 0.2 }), thread({ followClearance: true })];
  const p = P.readPart({ format: 'partcraft', version: 2, name: 'P', features: feats, printClearance: 0.5 });
  return p;
})();
out.partHoleGapBad = tryIt(() => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk, hole({ followHole: true, holeGap: 3 })] }));
out.partThread = R({ printClearance: 0.3 });
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
