// The Node oracle for the rest of print-lists.js (cleanLists, listsFileText, readListsFile, loadLists, saveLists,
// keepChoice, choiceState, updateChoice, effectiveBed, bodyMaterial, bodyOwnMaterial, groupByMaterial, massAndCost,
// fitsBed, weights, migrateBed, addEntry, changeEntry, removeEntry): prints the FNV-1a 64 hash of each case the Rust test
// `print_lists_rest_match_the_js_under_node` compares.
//   node tests/asm_print_lists_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const PL = await import(new URL('print-lists.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const tryIt = (fn) => { try { return fn(); } catch (e) { return { error: e.message }; } };
const out = {};
out.consts = { MAX: PL.MAX, KINDS: PL.KINDS, LISTS_KEY: PL.LISTS_KEY, MY_PRINTER: PL.MY_PRINTER };
const pr = (name, extra) => ({ name, bed: [220, 220, 250], nozzles: [0.4, 0.6], nozzle: 0.4, ...extra });
const mat = (name, extra) => ({ name, kind: 'PLA', density: 1240, price: 25, shrink: 0.5, wall: 0.4, ...extra });
out.cleanLists = [
  null, {}, [], 'x',
  { printers: [pr('A'), pr('a'), pr('B'), { name: 'bad' }, null, 5], materials: [mat('PLA'), mat('pla'), mat('PetG', { kind: 'PETG', density: 1270 }), { name: 'Bad', density: 5 }] },
  { printers: 'x', materials: null },
  { printers: Array.from({ length: 205 }, (_, i) => pr('P' + i)) },
  { printers: Array.from({ length: 205 }, (_, i) => pr('P' + ((i % 150) + 1))) },
  { materials: Array.from({ length: 205 }, (_, i) => mat('M' + i)) },
  { printers: Array.from({ length: 1005 }, (_, i) => pr('P' + i)) },
].map((l) => PL.cleanLists(l));
const small = { printers: [pr('My P', { nozzles: [0.4, 0.6, 0.4], nozzle: 0.6, kind: 'resin', shape: 'round', origin: 'centre' })], materials: [mat('PLA', { price: 25.5 })] };
out.fileText = [PL.listsFileText(small), PL.listsFileText({}), PL.listsFileText(null)];
const text = PL.listsFileText(small);
out.readFile = [
  tryIt(() => PL.readListsFile(text)), tryIt(() => PL.readListsFile('bad')), tryIt(() => PL.readListsFile(null)), tryIt(() => PL.readListsFile(5)),
  tryIt(() => PL.readListsFile('{"format":"other"}')), tryIt(() => PL.readListsFile('{"format":"partcraft-printers","printers":[],"materials":[]}')),
  tryIt(() => PL.readListsFile('{"format":"partcraft-printers","printers":[{"name":"A","bed":[220,220,250]}],"materials":[]}')),
  tryIt(() => PL.readListsFile('{"format":"partcraft-printers","printers":[{"name":"A","bed":[220,220,250]},{"name":"a","bed":[200,200,200]}],"materials":[{"name":"PLA","density":1240}]}')),
  tryIt(() => PL.readListsFile(text, { printers: [pr('Other'), pr('my p', { nozzles: [0.8] })], materials: [mat('PLA', { density: 1200 }), mat('ABS', { kind: 'ABS', density: 1050 })] })),
  tryIt(() => PL.readListsFile('x'.repeat(400001))),
  tryIt(() => PL.readListsFile('{"format":"partcraft-printers","printers":' + '[' + '{"name":"A","bed":[220,220,250]},'.repeat(600) + '{"name":"Z","bed":[220,220,250]}]' + ',"materials":[]}')),
].map((x) => x);
const lists = { printers: [pr('P1', { nozzles: [0.4, 0.6, 0.8], nozzle: 0.6 }), pr('P2', { nozzles: [], nozzle: 0.4 })], materials: [mat('PLA'), mat('PETG', { kind: 'PETG', density: 1270 })] };
out.keep = [
  PL.keepChoice(lists, { printer: 'p1', nozzle: 0.4, material: 'pla' }), PL.keepChoice(lists, { printer: 'P1', nozzle: 1.2 }),
  PL.keepChoice(lists, { printer: 'P2', nozzle: 0.4 }), PL.keepChoice(lists, { printer: 'P1', nozzle: 0.6, material: 'PetG' }),
  PL.keepChoice(lists, { printer: 'nope', material: 'nope' }), PL.keepChoice(lists), PL.keepChoice(lists, { nozzle: 0.4 }),
  PL.keepChoice({ printers: [], materials: [] }, { printer: 'P1', nozzle: 0.4, material: 'PLA' }),
];
const kept = PL.keepChoice(lists, { printer: 'P1', nozzle: 0.4, material: 'PLA' });
out.choiceState = [
  PL.choiceState(lists, kept), PL.choiceState(lists, null), PL.choiceState(lists, {}),
  PL.choiceState(lists, { printer: { ...lists.printers[0], nozzle: 0.8 }, material: { ...lists.materials[0] } }),
  PL.choiceState(lists, { printer: { ...lists.printers[0], bed: [200, 200, 200] }, material: { name: 'PLA', density: 1200 } }),
  PL.choiceState(lists, { printer: { name: 'Gone', bed: [220, 220, 250] }, material: { name: 'Gone', density: 1 } }),
  PL.choiceState(lists, { material: { name: 'PLA', density: 1240, price: 25, shrink: 0.5, wall: 0.4 } }),
];
out.updateChoice = [PL.updateChoice(lists, kept), PL.updateChoice(lists, {}), PL.updateChoice(lists, null)];
out.beds = [PL.effectiveBed(null), PL.effectiveBed({}), PL.effectiveBed(kept)];
const k2 = { material: PL.cleanMaterial(mat('PLA')), bodies: { b1: PL.cleanMaterial(mat('PETG', { kind: 'PETG', density: 1270 })), 'b2': null } };
out.bodies = [
  PL.bodyMaterial(k2, { material: mat('PETG', { density: 1270 }) }), PL.bodyMaterial(k2, { material: { name: 'bad', density: 1 } }),
  PL.bodyMaterial(k2, {}), PL.bodyMaterial(null, {}), PL.bodyOwnMaterial(k2, 'b1'), PL.bodyOwnMaterial(k2, 'b2'), PL.bodyOwnMaterial(k2, 'b9'), PL.bodyOwnMaterial(null, 'b1'),
];
out.groups = [
  PL.groupByMaterial([{ id: 'a', material: mat('PETG', { kind: 'PETG', density: 1270 }) }, { id: 'b' }, { id: 'c', material: mat('PETG', { density: 1270 }) }, { id: 'd', material: { name: 'bad', density: 1 } }, { id: 'e', material: mat('PLA') }], k2),
  PL.groupByMaterial([{ id: 'a' }, { id: 'b' }], null),
  PL.groupByMaterial([], k2),
];
out.mass = [
  PL.massAndCost(1000, { density: 1240, price: 25 }), PL.massAndCost(0, { density: 1240, price: 25 }), PL.massAndCost(-1, { density: 1240, price: 25 }),
  PL.massAndCost(NaN, { density: 1240, price: 25 }), PL.massAndCost(1000, null), PL.massAndCost(1000, {}), PL.massAndCost(12345.678, { density: 1270, price: 19.99 }),
  PL.massAndCost(1e9, { density: 1240, price: 25 }),
];
out.fits = [
  PL.fitsBed([200, 200, 200], lists.printers[0]), PL.fitsBed([200, 200, 250.0000005], lists.printers[0]), PL.fitsBed([200, 200, 250.01], lists.printers[0]),
  PL.fitsBed([250, 200, 100], lists.printers[0]), PL.fitsBed([300, 200, 100], lists.printers[0]), PL.fitsBed([200, 200], lists.printers[0]),
  PL.fitsBed(null, lists.printers[0]), PL.fitsBed([1000, 1000, 10], null), PL.fitsBed([100, 200, 100], { bed: [300, 300, 300], shape: 'round' }),
  PL.fitsBed([300, 300, 100], { bed: [300, 300, 300], shape: 'round' }), PL.fitsBed([300, 300, 100], { bed: [500, 500, 300], shape: 'rect' }),
];
out.weights = [
  PL.weights([{ id: 'b1', volume: 1000 }, { id: 'b2', volume: 2000 }], k2, null),
  PL.weights([{ id: 'b1', volume: 1000 }, { id: 'b2', volume: 2000 }], { material: PL.cleanMaterial(mat('PLA')) }, null),
  PL.weights([{ id: 'b1', volume: 1000 }, { id: 'x', volume: 500 }], k2, null),
  PL.weights([], k2, 3000), PL.weights([{ id: 'b1', volume: 1000 }], k2, 3000), PL.weights([{ id: 'b1', volume: 'x' }], k2, 3000),
  PL.weights(null, null, 3000), PL.weights(null, null, null), PL.weights([{ id: 'b1', volume: 1000.5 }, { id: 'b2', volume: 2000.25 }], k2, null),
  PL.weights([{ id: 'b1', volume: 1000 }, { id: 'b3', volume: 1000 }], k2, null),
];
out.migrate = [PL.migrateBed(null), PL.migrateBed(undefined), PL.migrateBed(false), PL.migrateBed([220, 220, 250]), PL.migrateBed([1, 2]), PL.migrateBed('220')];
const baseList = [pr('A'), pr('B'), pr('C')];
out.edits = [
  tryIt(() => PL.addEntry(baseList, pr('D'))), tryIt(() => PL.addEntry(baseList, pr('a'))), tryIt(() => PL.addEntry(baseList, { name: 'bad' })),
  tryIt(() => PL.changeEntry(baseList, pr('b', { bed: [300, 300, 300] }))), tryIt(() => PL.changeEntry(baseList, pr('Z'))),
  tryIt(() => PL.removeEntry(baseList, 'a')), tryIt(() => PL.removeEntry(baseList, 'B')), tryIt(() => PL.removeEntry(baseList, 'zzz')),
  tryIt(() => PL.addEntry([mat('PLA')], mat('PETG', { kind: 'PETG', density: 1270 }), 'materials')), tryIt(() => PL.addEntry([mat('PLA')], mat('pla', { density: 1200 }), 'materials')),
  tryIt(() => PL.removeEntry([mat('PLA'), mat('PETG')], 'PETG')), tryIt(() => PL.changeEntry([mat('PLA')], mat('PLA', { density: 1200 }), 'materials')),
];
out.storage = (() => {
  const store = new Map();
  const fake = { getItem: (k) => (store.has(k) ? store.get(k) : null), setItem: (k, v) => { store.set(k, v); } };
  const bad = { getItem: () => { throw new Error('x'); }, setItem: () => { throw new Error('x'); } };
  const out1 = [PL.loadLists(), PL.loadLists(fake), PL.loadLists(bad), PL.loadLists({ getItem: () => 'not json' }), PL.loadLists({ getItem: () => '' })];
  const saved = [PL.saveLists(small, fake), store.get(PL.LISTS_KEY), PL.loadLists(fake), PL.saveLists(small, bad), PL.saveLists(small)];
  const throwingSet = { setItem: () => { throw new Error('full'); } };
  saved.push(PL.saveLists(small, throwingSet));
  return { loads: out1, saved };
})();
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
