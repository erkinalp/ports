// The Node oracle for cam-kin.js's solver, cam-cycle.js and cam-postdef.js's runner (slice PAR-004): prints the
// FNV-1a 64 hash of each group the Rust test `cam_post` (tests/cam_post_oracle.rs) compares.
//   node tests/asm_cam_post_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_post_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const KIN = await import(new URL('cam-kin.js', appDir).href);
const CYC = await import(new URL('cam-cycle.js', appDir).href);
const P = await import(new URL('cam-postdef.js', appDir).href);
const fx = JSON.parse(readFileSync(new URL('./fixtures/cam_post_fixture.json', import.meta.url), 'utf8'));

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e && e.message ? e.message : String(e) }; } };
const out = {};

// ---------------------------------------------------------------- cam-kin solver
const machines = [
  { kin: 'none' },
  { kin: 'a', rotaryIn: 'head' },
  { kin: 'a', rotaryIn: 'table', pivot: [0, 0, 100] },
  { kin: 'b', rotaryIn: 'head' },
  { kin: 'ac', rotaryIn: 'head', tcp: true, tiltMax: 90 },
  { kin: 'ac', rotaryIn: 'table', pivot: [10, 20, 30] },
  { kin: 'bc', rotaryIn: 'head', tcp: true },
];
const vecs = [[0, 0, 1], [0, -0.5, 0.8660254037844387], [0.5, 0, 0.8660254037844387], [0.1, 0.2, 0.97], [0, 0, -1], [0.6, 0.8, 0]];
const prevs = [null, { a: 150, c: -170 }, { a: 30, b: 10, c: 20 }, { c: 400 }];
const kin = [];
for (const m of machines) {
  const sol = [];
  for (const v of vecs) for (const prev of prevs) sol.push(try_(() => KIN.solveAngles(m, v, prev)));
  const angs = [{}, { a: 30 }, { b: -45, c: 120 }, { a: 12.5, c: 90 }, { a: 0, b: 0, c: 0 }, { a: 100, c: -30 }];
  const heads = angs.map((a) => KIN.headMatrix(m, a));
  const vecsOf = angs.map((a) => KIN.vectorOf(m, a));
  const outs = angs.map((a) => try_(() => KIN.outputTransform(m, a)));
  const keeps = outs.map((o) => (o && o.M ? KIN.keepsZ(o.M) : null));
  kin.push({ m, sol, heads, vecsOf, outs, keeps });
}
out.kin = { machines: kin, idle: KIN.keepsZ(KIN.IDENTITY), errs: ['no_rotary', 'plane', 'tilt', 'head_needs_tcp', 'other'].map((code) => KIN.kinMessage(code === 'other' ? new Error('plain') : new KIN.KinError(code, { axis: 'A', plane: 'YZ', tilt: 123.4567, max: 90 }))) };

// ---------------------------------------------------------------- cam-cycle
const cycCases = [
  { kind: 'drill', init: 2, f: 200, dwell: 0, holes: [{ at: [1, 2], r: 1, z: -5, q: 0, ret: 'r' }] },
  { kind: 'peck', init: 2, f: 150, dwell: 0.25, reduce: 0, qmin: 1, holes: [{ at: [1, 2], r: 1, z: -6, q: 3, ret: 'init' }, { at: [3, 4], r: 1.5, z: -2, q: 1, ret: 'r' }] },
  { kind: 'chipbreak', init: 1, f: 100, dwell: 0, reduce: 0.5, qmin: 1, holes: [{ at: [0, 0], r: 0.5, z: -8, q: 4, ret: 'r' }] },
];
out.cycle = {
  peck: [CYC.peckSteps(3, 0, 1, 10), CYC.peckSteps(3, 0.5, 1, 10), CYC.peckSteps(3, 0.5, 2, 10, 3), CYC.peckSteps(1, 0, 1, 0)],
  backoff: CYC.PECK_BACKOFF,
  exp: cycCases.map((m) => CYC.expandCycle(m)),
};

// ---------------------------------------------------------------- cam-postdef runner
const render = (postId, progId, opts = {}) => try_(() => {
  const def = P.parsePost(fx.posts[postId]);
  return P.renderPost(def, fx.programs[progId], opts);
});
out.mill = render('mill', 'mill', { note: 'Shop note (v2)' });
out.lathe = render('lathe', 'lathe');
out.multi = render('multi', 'multi');
out.table = render('multi', 'table');
out.probe = render('probe', 'probe');
out.semi = render('semi', 'semi', { note: 'copy 2' });
out.errs = {
  millOverLathe: render('mill', 'mill_over_lathe'),
  latheOverMill: render('lathe', 'lathe_over_mill'),
  probeInMill: render('mill', 'probe'),
  tableInMulti: render('multi', 'table'),
};
out.bare = render('bare', 'simple');

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
