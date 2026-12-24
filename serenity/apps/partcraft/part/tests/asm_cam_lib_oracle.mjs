// The Node oracle for the library, storage and solid halves of cam-materials.js, cam-machlib.js and cam-fixtures.js
// (slice PAR-006): prints the FNV-1a 64 hash of each group the Rust test `cam_lib` (tests/cam_lib_oracle.rs)
// compares.
//   node tests/asm_cam_lib_oracle.mjs /path/to/js-apps/partcraft-0.16.0/app
// The language catalogs are the Rust crate's own, so messages match cc_part::i18n::t at this tree.
import { readFileSync } from 'node:fs';
const appArg = process.argv[2];
if (!appArg) {
  console.error('usage: node asm_cam_lib_oracle.mjs <app dir>');
  process.exit(2);
}
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const langDir = new URL('../lang/', import.meta.url);
const I18N = await import(new URL('i18n.js', appDir).href);
const json05 = JSON.parse(readFileSync(new URL('en.json', langDir), 'utf8'));
const json014 = JSON.parse(readFileSync(new URL('0.14.0/en.json', langDir), 'utf8'));
I18N.init({ locale: 'en', strings: { ...json014, ...json05 } });
const CM = await import(new URL('cam-materials.js', appDir).href);
const ML = await import(new URL('cam-machlib.js', appDir).href);
const FX = await import(new URL('cam-fixtures.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) { h ^= BigInt(b); h = BigInt.asUintN(64, h * 0x100000001b3n); }
  return h.toString(16).padStart(16, '0');
};
const out = {};
const try_ = (f) => { try { return f(); } catch (e) { return { error: e.message }; } };
const mkStore = (init = {}) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => { m.set(k, String(v)); }, _m: m };
};
const raw = (st, k) => (st._m.has(k) ? st._m.get(k) : null);

// ---------------------------------------------------------------- cam-materials.js
const mA = CM.newMaterial('steel', 'A'), mB = CM.newMaterial('aluminum', 'B'), mN = CM.newMaterial();
out.matNew = [
  mN, CM.newMaterial('steel'), CM.newMaterial('nope'), CM.newMaterial('steel', 'My Steel'),
  CM.newMaterial('aluminum', '  a\u0001b  ', ['ab', 'ab 2']),
  CM.newMaterial('steel', '', ['mfg.cutmat.new_name']), CM.newMaterial('aluminum', 'x'.repeat(80)),
];
const own = CM.newMaterial('steel', 'Mine');
own.vc = 150; own.note = 'rough';
out.matOf = [
  CM.materialOf(null), CM.materialOf({}), CM.materialOf({ material: 'steel' }), CM.materialOf({ material: 'nope' }),
  CM.materialOf({ material: 'steel', materialOwn: own }), CM.materialOf({ materialOwn: { bad: 1 } }),
  CM.materialOf({ material: 'aluminum', materialOwn: null }), CM.materialOf({ material: 'steel', materialOwn: { ...own, vc: 0 } }),
];
out.matOwn = [
  CM.isOwn(own), CM.isOwn(CM.materialOf({ material: 'steel' })), CM.isOwn(null), CM.isOwn({ name: 'x' }), CM.isOwn('steel'),
  CM.materialLabel(own), CM.materialLabel(CM.materialOf({ material: 'steel' })), CM.materialLabel(null),
  CM.materialLabel(CM.materialOf({})), CM.materialLabel(CM.materialOf({ material: 'nope' })),
  CM.sameMaterial(own, { ...own }), CM.sameMaterial(own, { ...own, name: 'Other' }), CM.sameMaterial(own, { ...own, base: 'steel' }),
  CM.sameMaterial(own, { ...own, vc: 151 }), CM.sameMaterial(own, { ...own, note: '' }), CM.sameMaterial({ ...own, note: '' }, { ...own, note: '' }),
  CM.sameMaterial(null, own), CM.sameMaterial(own, null), CM.sameMaterial('a', 'a'),
];
const matList = [mA, mB, { bad: 1 }, CM.materialOf({ material: 'steel' })];
const matText = CM.exportMaterials(matList, 'my table');
const big = []; for (let i = 0; i < 205; i++) big.push(CM.newMaterial('steel', 'T' + i));
out.matFile = {
  text: matText,
  read: try_(() => CM.readMaterials(matText)),
  readObj: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 1, materials: [mA, { bad: 1 }] })),
  badJson: try_(() => CM.readMaterials('not json')),
  badFmt: try_(() => CM.readMaterials({ format: 'x' })),
  newer: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 2 })),
  older: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 0.5 })),
  noList: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 1 })),
  listStr: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 1, materials: 'no' })),
  tooBig: try_(() => CM.readMaterials('x'.repeat(1000001))),
  versionStr: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: '2' })),
  versionStr1: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: '1' })),
  cut: try_(() => CM.readMaterials({ format: CM.CUTMAT_FORMAT, version: 1, materials: big })),
};
out.matMerge = [
  CM.mergeMaterials([mA, mB], [mB, mN]),
  CM.mergeMaterials([], []),
  CM.mergeMaterials([mA, mA], [{ ...mA, vc: 1 }]),
];
{
  const st = mkStore(), log = [];
  log.push(CM.savedMaterials(st));
  log.push(CM.saveMaterial(mA, '', st));
  log.push(CM.saveMaterial(mB, '', st));
  log.push(CM.saveMaterial({ ...mB, name: 'C' }, 'B', st));
  log.push(CM.savedMaterials(st));
  log.push(raw(st, CM.CUTMAT_KEY));
  log.push(CM.saveMaterial({ bad: 1 }, '', st));
  log.push(CM.saveMaterial(mN, 'Nope', st));
  log.push(CM.saveMaterials([mB, { ...mA, vc: 250 }], st));
  log.push(CM.savedMaterials(st));
  log.push(CM.saveMaterials([mB], null));
  log.push(CM.removeMaterial('A', st));
  log.push(CM.removeMaterial('Nope', st));
  log.push(CM.removeMaterial('A', null));
  log.push(CM.savedMaterials(st));
  log.push(CM.savedMaterials(null));
  log.push(CM.saveMaterial(mA, '', null));
  log.push(raw(st, CM.CUTMAT_KEY));
  const broken = mkStore({ [CM.CUTMAT_KEY]: 'garbage' });
  log.push(CM.savedMaterials(broken));
  log.push(CM.saveMaterial(mA, '', broken));
  log.push(raw(broken, CM.CUTMAT_KEY));
  const none = mkStore();
  log.push(CM.savedMaterials(none), CM.removeMaterial('A', none), raw(none, CM.CUTMAT_KEY));
  out.matStore = log;
}

// ---------------------------------------------------------------- cam-machlib.js
const e0 = ML.EXAMPLES();
out.machNew = [
  ML.newMachineDef(), ML.newMachineDef({ name: 'X' }), ML.newMachineDef({ kind: 'lathe', rotary: { a: [-90, 90] } }),
  ML.newMachineDef({ extra: 1, pockets: 4 }), e0,
];
const m1 = ML.readMachineDef(e0[0]), m4 = ML.readMachineDef(e0[2]);
const mlText = ML.exportMachines([e0[0], e0[1]], 'shop');
const many = []; for (let i = 0; i < 201; i++) many.push(ML.newMachineDef({ name: 'M' + i }));
out.machFile = {
  text: mlText,
  read: try_(() => ML.readMachines(mlText)),
  readObj: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 1, machines: [e0[0]] })),
  badJson: try_(() => ML.readMachines('not json')),
  badFmt: try_(() => ML.readMachines({ format: 'x' })),
  newer: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 2 })),
  older: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 0.5 })),
  noList: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 1 })),
  tooMany: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 1, machines: many })),
  badOne: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: 1, machines: [{ name: 'x', kind: 'lathe', post: 'nope' }] })),
  badExport: try_(() => ML.exportMachines([{ bad: 1 }], '')),
  versionStr: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: '2' })),
  versionStr1: try_(() => ML.readMachines({ format: ML.MACHINE_FORMAT, version: '1' })),
  tooBig: try_(() => ML.readMachines('x'.repeat(1000001))),
};
out.machMerge = [ML.mergeMachines([m1], [m1, m4]), ML.mergeMachines([], [])];
{
  const st = mkStore(), log = [];
  log.push(ML.savedMachines(st));
  log.push(ML.saveMachine(e0[0], '', st));
  log.push(ML.saveMachine(e0[1], '', st));
  log.push(ML.saveMachine({ ...e0[1], name: 'M2' }, e0[1].name, st));
  log.push(ML.savedMachines(st));
  log.push(raw(st, ML.MACHINE_KEY));
  log.push(try_(() => ML.saveMachine({ bad: 1 }, '', st)));
  log.push(ML.saveMachine(e0[2], 'Nope', st));
  log.push(ML.saveMachines([e0[0], { ...e0[1], rapid: 9000 }], st));
  log.push(ML.savedMachines(st));
  log.push(ML.saveMachines([m1], null));
  log.push(ML.removeMachine(e0[0].name, st));
  log.push(ML.removeMachine('Nope', st));
  log.push(ML.removeMachine(e0[0].name, null));
  log.push(ML.savedMachines(st));
  log.push(ML.savedMachines(null));
  log.push(raw(st, ML.MACHINE_KEY));
  const broken = mkStore({ [ML.MACHINE_KEY]: 'garbage' });
  log.push(ML.savedMachines(broken), ML.saveMachine(e0[0], '', broken), raw(broken, ML.MACHINE_KEY));
  const none = mkStore();
  log.push(ML.savedMachines(none), ML.removeMachine('M', none), raw(none, ML.MACHINE_KEY));
  out.machStore = log;
}
{
  const mk = () => ({ preset: 'fanuc', maxRpm: 12000, rapid: 5000, toolChange: 15, kin: 'none', rotaryIn: 'table', tcp: true, at: [1, 2, 3], extra: 'keep' });
  const apply = (m, def) => { try { return ML.applyMachineDef(m, def); } catch (e) { return { error: e.message }; } };
  const r = [];
  r.push(apply(mk(), null));
  r.push(apply(mk(), e0[2]));
  r.push(apply(mk(), e0[0]));
  r.push(apply(mk(), { bad: 1 }));
  r.push(apply({ def: ML.readMachineDef(e0[0]) }, e0[0]));
  r.push(apply(mk(), 0), apply(mk(), ''), apply(mk(), false));
  out.machApply = r;
  out.machChanged = [
    ML.changedFromMachine({ def: ML.readMachineDef(e0[0]), post: 'grbl', maxRpm: 18000, rapid: 8000, toolChange: 0, kin: 'none', rotaryIn: 'table' }),
    ML.changedFromMachine({ def: ML.readMachineDef(e0[0]), post: 'fanuc', maxRpm: 9000, rapid: 8000, toolChange: 0, kin: 'a', rotaryIn: 'head' }),
    ML.changedFromMachine({ def: ML.readMachineDef(e0[2]), post: 'grbl', rapid: 8000, rotaryIn: 'table' }),
    ML.changedFromMachine({}), ML.changedFromMachine({ def: null }), ML.changedFromMachine(null), ML.changedFromMachine({ def: { post: 'x' } }),
  ];
  out.machOrigin = [
    ML.workOriginAt(e0[0], { at: [1, 2, 3] }), ML.workOriginAt(e0[0], { at: [1, 'x', 3] }), ML.workOriginAt(e0[0], { at: [1, 2] }),
    ML.workOriginAt(e0[0], {}), ML.workOriginAt(e0[0], null), ML.workOriginAt(null, { at: [null, 0, 3.5] }),
    ML.workOriginAt(e0[0], { at: [1, 2, 3, 4] }), ML.workOriginAt(e0[0], { at: [NaN, 2, Infinity] }),
  ];
}

// ---------------------------------------------------------------- cam-fixtures.js
const fv = FX.newFixture('vise', 'v1'), fc = FX.newFixture('clamp', 'c1'), fb = FX.newFixture('block', 'b1');
const fv2 = FX.newFixture('vise', 'v2', { name: 'Big', jawW: 200, extra: 'x' });
out.fixNew = [fv, fc, fb, fv2, FX.newFixture('clamp', 'c2', { boltH: 0 }), FX.fixtureName(fv), FX.fixtureName(fv2), FX.fixtureName(fc), FX.fixtureName(fb)];
const stockMin = [-50, -40, 0], stockMax = [50, 40, 20];
out.fixVise = [
  FX.viseAroundStock(fv, stockMin, stockMax, 5), FX.viseAroundStock(fv, [-10, -7, 2], [13, 9, 8], 2.5),
  FX.viseAroundStock(fv2, stockMin, stockMax, 0), FX.viseAroundStock({ ...fv, base: 0 }, [1, 1, 1], [2, 3, 4], 0.5),
];
out.fixSmall = [FX.smallestWidth(fv), FX.smallestWidth(fc), FX.smallestWidth(fb), FX.smallestWidth(FX.newFixture('clamp', 'c3', { boltH: 0 })),
  FX.smallestWidth(FX.newFixture('vise', 'v3', { jawT: 4, jawW: 300 }))];
const meshJson = (m) => ({ positions: Array.from(m.positions), indices: Array.from(m.indices) });
const fvi = FX.newFixture('vise', 'v4', { x: 10, y: -20, z: 5, turn: 37.5, jawW: 80, jawH: 30, jawT: 12, opening: 40, base: 25 });
const fct = FX.newFixture('clamp', 'c4', { x: -3, y: 7, z: 1, turn: -90, l: 50, w: 15, h: 9, boltD: 8, boltH: 14 });
const fbd = FX.newFixture('block', 'b4', { x: 2, y: 3, z: -1, turn: 180, l: 30, w: 20, h: 10 });
const fv0 = FX.newFixture('vise', 'v5', { jawW: 60, jawH: 20, jawT: 10, opening: 50, base: 0 });
out.fixMesh = {
  vise: meshJson(FX.fixtureMesh(fvi)),
  viseO: meshJson(FX.fixtureMesh(fvi, [10, -5, 2])),
  clamp: meshJson(FX.fixtureMesh(fct)),
  block: meshJson(FX.fixtureMesh(fbd)),
  noBase: meshJson(FX.fixtureMesh(fv0, [1, 1, 1])),
  zero: meshJson(FX.fixtureMesh(FX.newFixture('clamp', 'c5', { boltH: 0, l: 10, w: 4, h: 3 }))),
  all: (() => { const m = FX.fixturesMesh([fvi, fct, fbd], [2, -3, 1]); return meshJson(m); })(),
  allEmpty: meshJson(FX.fixturesMesh([], [0, 0, 0])),
  allOne: meshJson(FX.fixturesMesh([fvi], [0, 0, 0])),
  obstacles: FX.obstacles([fvi, fct], [2, -3, 1]).map((o) => ({ ...o, mesh: meshJson(o.mesh) })),
  obstaclesEmpty: FX.obstacles([], [0, 0, 0]),
  obstaclesOne: FX.obstacles([fbd], [0, 0, 0]).map((o) => ({ ...o, mesh: meshJson(o.mesh) })),
};
out.fixStart = FX.starterFixtures();
{
  const st = mkStore(), log = [];
  log.push(FX.savedFixtures(st));
  log.push(FX.libraryFixtures(st));
  log.push(FX.saveFixture({ ...fvi, name: 'Vise A' }, st));
  log.push(FX.saveFixture({ ...fct, name: 'Clamp A' }, st));
  log.push(FX.savedFixtures(st));
  log.push(raw(st, FX.FIXTURES_KEY));
  log.push(FX.saveFixture({ ...fvi, name: 'Vise A', jawW: 99 }, st));
  log.push(FX.savedFixtures(st));
  log.push(FX.saveFixture({ ...fvi, name: '' }, st));
  log.push(try_(() => FX.saveFixture({ ...fvi, name: 'Bad', kind: 'nope' }, st)));
  log.push(try_(() => FX.saveFixture({ ...fvi, name: 'BadId', id: 'a b' }, st)));
  log.push(FX.saveFixture({ ...fv, name: '  Clean Me  ' }, st));
  log.push(FX.deleteFixture('Clamp A', st));
  log.push(FX.deleteFixture('Nope', st));
  log.push(FX.savedFixtures(st));
  log.push(FX.libraryFixtures(st));
  log.push(FX.saveFixture({ ...fvi, name: 'X' }, null));
  log.push(FX.saveFixture({ ...fvi, name: 'X' }, st));
  log.push(FX.deleteFixture('Nope', null));
  log.push(FX.deleteFixture('Vise A', st));
  log.push(raw(st, FX.FIXTURES_KEY));
  const broken = mkStore({ [FX.FIXTURES_KEY]: 'garbage' });
  log.push(FX.savedFixtures(broken), FX.saveFixture({ ...fv, name: 'B' }, broken), raw(broken, FX.FIXTURES_KEY));
  const junk = mkStore({ [FX.FIXTURES_KEY]: JSON.stringify([{ bad: 1 }, null, { ...fv, name: '' }, { ...fv, name: 'Ok' }, 5]) });
  log.push(FX.savedFixtures(junk));
  const manySaved = []; for (let i = 0; i < 205; i++) manySaved.push({ ...fv, name: 'S' + i });
  const many = mkStore({ [FX.FIXTURES_KEY]: JSON.stringify(manySaved) });
  log.push(FX.savedFixtures(many).length, FX.saveFixture({ ...fv, name: 'New' }, many));
  const bigRaw = mkStore({ [FX.FIXTURES_KEY]: JSON.stringify([{ ...fv, name: 'x'.repeat(60), note: 'y'.repeat(600) }]) });
  log.push(FX.savedFixtures(bigRaw).length);
  out.fixStore = log;
}

for (const [k, val] of Object.entries(out)) console.log(k, fnv(JSON.stringify(val)));
