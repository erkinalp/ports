// The Node oracle for the small part-file keys (`fileColours`, `exportVisibleOnly`, `measureUnits`, `nozzle`): prints
// the FNV-1a 64 hash of each case the Rust test `part_extra_keys_match_the_js_under_node` compares.
//   node tests/asm_part_extra_oracle.mjs /path/to/js-apps/partcraft/app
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

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const base = { format: 'partcraft', version: 2, name: 'P', features: [] };
const raw = (extra) => ({ ...base, ...extra });
const R = (extra) => P.readPart(raw(extra));
const out = {};
out.base = R({});
out.fileColours = [R({ fileColours: true }), R({ fileColours: false }), R({ fileColours: 0 }), R({ fileColours: 'false' }), R({ fileColours: null }), R({ fileColours: false, exportVisibleOnly: true })];
out.export = [R({ exportVisibleOnly: false }), R({ exportVisibleOnly: true }), R({ exportVisibleOnly: 1 }), R({ exportVisibleOnly: 'true' }), R({ exportVisibleOnly: {} }), R({ exportVisibleOnly: null })];
out.nozzle = [0.4, 0.1, 2, 0.09, 2.01, '0.4', null, true, 1.5, 0].map((nozzle) => R({ nozzle }));
out.measure = [{ unit: 'in' }, { unit: 'mm' }, { unit: 'mm', dual: true }, { unit: 'in', style: 'fraction', step: 8, dual: true }, { unit: 'ftin', style: 'fraction' }, { unit: 'in', style: 'bad' }, { unit: 'in', step: 3 }, { unit: 'x' }, { unit: 'in', style: 'decimal', step: 16 }, {}, null, 'in'].map((measureUnits) => R({ measureUnits }));
out.size = [
  R({ measureUnits: { unit: 'in' }, sizeUnits: { unit: 'in' } }),
  R({ measureUnits: { unit: 'mm' }, sizeUnits: { unit: 'mm' } }),
  R({ measureUnits: { unit: 'mm', dual: true }, sizeUnits: { unit: 'mm', dual: true } }),
  R({ measureUnits: null, sizeUnits: { unit: 'ftin', style: 'fraction', step: 16 } }),
  R({ measureUnits: { unit: 'in', dual: true }, sizeUnits: { unit: 'in', style: 'fraction', step: 8, dual: true } }),
];
out.all = R({ fileColours: false, exportVisibleOnly: true, measureUnits: { unit: 'in', style: 'fraction', step: 8, dual: true }, sizeUnits: { unit: 'in', style: 'fraction', step: 8, dual: true }, nozzle: 0.4 });
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
