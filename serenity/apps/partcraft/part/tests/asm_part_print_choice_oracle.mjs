// The Node oracle for print-lists.js `cleanPrinter` / `cleanMaterial` / `cleanChoice` / `choiceNozzle` and the part key
// `printChoice`: prints the FNV-1a 64 hash of each case the Rust test `part_print_choice_matches_the_js_under_node` compares.
//   node tests/asm_part_print_choice_oracle.mjs /path/to/js-apps/partcraft/app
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
const PL = await import(new URL('print-lists.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.consts = { MAX: PL.MAX, KINDS: PL.KINDS };
const pr = (extra) => ({ name: 'P1', bed: [220, 220, 250], nozzles: [0.4, 0.6, 0.4, 0.8], nozzle: 0.6, kind: 'filament', shape: 'rect', origin: 'frontleft', ...extra });
out.printers = [
  null, {}, [], 'x',
  pr({}), pr({ kind: 'resin', shape: 'round', origin: 'centre' }), pr({ kind: 'bad', shape: 'x', origin: 'y' }),
  pr({ name: '  a\u0001b\u007f ' }), pr({ name: '' }), pr({ name: null }), pr({ name: 5 }), pr({ name: 'n'.repeat(80) }),
  pr({ bed: [220, 220] }), pr({ bed: [220, 220, '250'] }), pr({ bed: [9.9, 220, 250] }), pr({ bed: [220, 2000, 5000] }), pr({ bed: [220, 220, 5000.1] }), pr({ bed: null }), pr({ bed: '220' }), pr({ bed: [10, 10, 10] }),
  pr({ nozzles: 'x' }), pr({ nozzles: null }), pr({ nozzles: [] }), pr({ nozzles: [], nozzle: 0.4 }), pr({ nozzles: [0.4, '0.6', 2, 2.1, 0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 0.9, 1.1], nozzle: 0.5 }),
  pr({ nozzles: [0.4, 0.6], nozzle: 0.8 }), pr({ nozzles: [0.4, 0.6], nozzle: '0.6' }), pr({ nozzles: [0.4, 0.4, 0.4] }), pr({ nozzles: [0.4, 0.6, 0.4] }),
].map((p) => PL.cleanPrinter(p));
out.materials = [
  null, {}, [], 'x', pr({}),
  { name: 'PLA', kind: 'PLA', density: 1240, price: 25, shrink: 0.5, wall: 0.4 },
  { name: 'PetG', kind: 'PETG', density: 1270 }, { name: 'X', kind: 'unknown', density: 1500, price: 0, shrink: 0, wall: 0.8 },
  { name: 'Min', kind: 'other', density: 100, price: 0, shrink: 0, wall: 0.1 }, { name: 'Max', kind: 'resin', density: 30000, price: 100000, shrink: 20, wall: 10 },
  { name: 'BadD', density: 99.9 }, { name: 'BadD2', density: 30000.1 }, { name: 'D1', density: '1240' },
  { name: 'M', density: 1200, price: -1, shrink: -1, wall: 0.05 }, { name: 'M2', density: 1200, price: 100001, shrink: 21, wall: 11 },
  { name: '  a\u0001b\u007f ', density: 1200 }, { name: '  ', density: 1200 }, { name: null, density: 1200 }, { name: 'n'.repeat(80), density: 1200 },
].map((m) => PL.cleanMaterial(m));
const printer = pr({});
const material = { name: 'PLA', kind: 'PLA', density: 1240 };
out.choices = [
  null, [], 'x', {},
  { printer }, { printer, nozzle: 0.5 }, { printer, nozzle: 0.05 }, { printer: pr({ nozzles: [], nozzle: 0.4 }), nozzle: 0.05 },
  { material }, { printer, material }, { printer, material, nozzle: 0.4 },
  { bodies: { b1: material, 'bad id!': material, 'a.b:c-d_e': material, 'x': null, 'y': { name: 'PETG', density: 1270 }, 'z': { name: 'Bad', density: 5 } } },
  { bodies: [material] }, { bodies: null }, { printer: null, material: null }, { nozzle: 0.5 },
  { printer, bodies: { 'f1': material, 'f2': { name: 'PETG', density: 1270, kind: 'PETG' } } },
].map((c) => PL.cleanChoice(c));
out.choiceNozzle = [
  PL.choiceNozzle(null), PL.choiceNozzle({}), PL.choiceNozzle({ nozzle: 0.5 }), PL.choiceNozzle({ printer: { nozzle: 0.4 } }),
  PL.choiceNozzle({ printer: { nozzles: [0.6, 0.8] } }), PL.choiceNozzle({ nozzle: 0, printer: { nozzle: 0.4 } }), PL.choiceNozzle({ nozzle: null, printer: { nozzle: 0.4, nozzles: [0.6] } }),
  PL.choiceNozzle({ printer: { nozzles: [] } }),
];
const R = (extra) => P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [], ...extra });
out.partChoice = [null, {}, 'x', [], { printer }, { printer, material, nozzle: 0.5 }, { material: { name: 'PLA', density: 1240 }, bodies: { b1: material } }].map((printChoice) => R({ printChoice }));
out.partAll = P.readPart({
  format: 'partcraft', version: 2, name: 'P',
  features: [
    { id: 'f1', type: 'sketch', name: 'S', plane: { kind: 'base', name: 'top' }, sketch: { entities: [], constraints: [] } },
    { id: 'f2', type: 'thread', name: 'T', form: 'iso', size: 'M6', faces: [], clearance: 0.15, followClearance: true },
  ],
  nozzle: 0.4, printChoice: { printer, material, nozzle: 0.4 }, printClearance: 0.3,
});
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
