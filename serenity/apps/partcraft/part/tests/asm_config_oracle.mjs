// The Node oracle for `asm_config` (asm-config-read.js): prints the FNV-1a 64 hash of the JSON of each case the Rust
// test `config_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_config_oracle.mjs /path/to/js-apps/partcraft/app/asm-config-read.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-config-read.js', import.meta.url));
const K = await import(pathToFileURL(jsArg).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const out = {};
const fam = '0123456789abcdef';
const mixed = JSON.parse('{"__proto__":"1","ok":"2"}');

out.readEntryCfg = [
  K.readEntryCfg(null),
  K.readEntryCfg([]),
  K.readEntryCfg({}),
  K.readEntryCfg({ name: 'M8', family: fam, saved: { vars: { w: '10' } } }),
  K.readEntryCfg({ name: '\u0001 M8 \t', family: fam, saved: { vars: { w: '10', bad: 5, '1bad': 'x', '__proto__': '1', 'a-b': '2', _ok: '1' }, active: '  Big  ', feat: { f1: true, f2: false, f3: 'yes', x1: true, f1234567890123456: false, f12345678901234567: true } } }),
  K.readEntryCfg({ name: '', family: fam, saved: { vars: {}, active: null } }),
  K.readEntryCfg({ name: 'X', family: '0123456789abcdeg', saved: { vars: {} } }),
  K.readEntryCfg({ name: 'X', family: fam, saved: { vars: {} } }),
  K.readEntryCfg({ name: 'X', family: fam, saved: { vars: {}, active: 'A', feat: [] } }),
  K.readEntryCfg({ name: 'X', family: fam, saved: { vars: { a: '1'.repeat(2000), b: '2'.repeat(2001) } } }),
  K.readEntryCfg({ name: 'X', family: fam, saved: { vars: mixed } }),
  K.readEntryCfg({ name: 'X', family: fam, saved: { vars: { s: '5' }, feat: { f1: true } }, extra: 1 }),
];
{
  const big = {};
  for (let i = 0; i < 2002; i++) big['v' + i] = String(i);
  out.readEntryCfgBig = K.readEntryCfg({ name: 'Big', family: fam, saved: { vars: big } });
  const sliced = { '1bad': 'x' };
  for (let i = 0; i < 2000; i++) sliced['a' + i] = String(i);
  out.readEntryCfgSliced = K.readEntryCfg({ name: 'Sliced', family: fam, saved: { vars: sliced } });
}

out.labelOf = [
  K.labelOf({ name: 'Bracket', cfg: { name: 'M8' } }),
  K.labelOf({ name: 'Bracket', cfg: { name: '' } }),
  K.labelOf({ name: 'Bracket' }),
  K.labelOf({ name: 'Bracket', cfg: {} }),
  K.labelOf({ name: 'Bracket', cfg: { name: 'Big' }, part: {} }),
];

const basePart = () => ({
  format: 'partcraft-part',
  name: 'Bracket',
  features: [
    { id: 'f1', name: 'Extrude1', type: 'extrude', depth: 10, suppressed: true },
    { id: 'f2', name: 'Fillet1', type: 'fillet', radius: 1 },
    { id: 'f3', name: 'Chamfer1', type: 'chamfer', size: 1 },
  ],
  params: { vars: [{ name: 'w', expr: '5' }, { name: 'h', expr: '3' }], links: [{ target: 'f1.depth', expr: 'w' }] },
  configs: { rows: [{ name: 'Small', values: { w: 5 } }, { name: 'Big', values: { w: 20 } }], active: 'Small' },
});

out.restoreSaved = [
  K.restoreSaved(basePart(), { vars: { w: '20' }, active: 'Big' }),
  K.restoreSaved(basePart(), { vars: { w: '20' }, active: 'Nope' }),
  K.restoreSaved(basePart(), { vars: {}, active: null, feat: { f1: false, f3: true } }),
  K.restoreSaved(basePart(), { vars: {}, active: null, feat: { f1: true, f2: true } }),
  K.restoreSaved(basePart(), { vars: { w: '7', h: '9', nope: '1' }, active: 'Small' }),
  K.restoreSaved({ format: 'partcraft-part', name: 'Plain', features: [{ id: 'f1', type: 'extrude', depth: 2 }] }, { vars: {}, active: null, feat: { f1: false } }),
  K.restoreSaved({ format: 'partcraft-part', name: 'NoCfg', features: [], configs: { rows: [], active: 'x' } }, { vars: {}, active: null }),
];

out.baseOf = [
  K.baseOf({ name: 'Bracket', part: basePart(), cfg: { name: 'Big', family: fam, saved: { vars: { w: '20' }, active: 'Big' } } }),
  K.baseOf({ name: 'Bracket', part: basePart() }),
  K.baseOf({ name: 'Bracket', part: basePart(), cfg: null }),
];

const cfgEntry = (name) => ({ name: 'Bracket', part: { configs: { rows: [{ name: 'M8', values: {} }, { name: 'M10', values: {} }], active: 'M8' } }, cfg: { name, family: fam, saved: { vars: {}, active: null } } });
out.hasName = [
  K.hasName(cfgEntry('M8')),
  K.hasName(cfgEntry('M10')),
  K.hasName(cfgEntry('M12')),
  K.hasName(cfgEntry('')),
  K.hasName({ name: 'x', part: {} }),
  K.hasName({ name: 'x', part: { configs: { rows: [] } }, cfg: { name: '' } }),
  K.hasName({ name: 'x', part: { configs: { rows: [{ name: 'A' }] } }, cfg: { name: 'a' } }),
];
out.missingConfigs = K.missingConfigs({
  parts: {
    p1: cfgEntry('M8'),
    p2: cfgEntry('M12'),
    p3: { name: 'Plain', part: {} },
    p4: cfgEntry('M8'),
    p5: { name: 'Empty', part: { configs: { rows: [] } }, cfg: { name: 'Gone' } },
  },
});

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
