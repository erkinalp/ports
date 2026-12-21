// The Node oracle for `asm_tree` (asm-tree.js): prints the FNV-1a 64 hash of the JSON of each case the Rust test
// `tree_matches_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_tree_oracle.mjs /path/to/js-apps/partcraft/app/asm-tree.js
import { fileURLToPath, pathToFileURL } from 'node:url';

const jsArg = process.argv[2] || fileURLToPath(new URL('../../../../../../../js-apps/partcraft/app/asm-tree.js', import.meta.url));
const T = await import(pathToFileURL(jsArg).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};

const NAMES = {
  'sub:s1': 'Base', 'sub:s2': 'Bracket',
  'inst:i1': 'Bolt (1)', 'inst:i2': 'Bolt (2)', 'inst:i3': 'Nut',
  'inst:i4': 'Injector bolt (1)', 'inst:i5': 'Injector bolt (2)', 'inst:i6': 'Bolt (3)',
  'inst:i7': 'Washer', 'inst:i8': 'Pin', 'inst:i9': 'Pin (2)', 'inst:i10': 'Pin (3)',
  'inst:i11': 'Spring', 'inst:i12': 'Pin (4)',
};
const names = (k, id) => NAMES[k + ':' + id] ?? id;

const flat1 = [
  { kind: 'sub', id: 's1', depth: 0 },
  { kind: 'inst', id: 'i4', depth: 1 },
  { kind: 'inst', id: 'i5', depth: 1 },
  { kind: 'inst', id: 'i3', depth: 1 },
  { kind: 'sub', id: 's2', depth: 1 },
  { kind: 'inst', id: 'i1', depth: 2 },
  { kind: 'inst', id: 'i2', depth: 2 },
  { kind: 'inst', id: 'i6', depth: 0 },
  { kind: 'inst', id: 'i7', depth: 0 },
  { kind: 'inst', id: 'i8', depth: 0 },
];
const flat2 = [
  { kind: 'inst', id: 'i1', depth: 0 },
  { kind: 'inst', id: 'i2', depth: 0 },
  { kind: 'inst', id: 'i3', depth: 0 },
  { kind: 'inst', id: 'i7', depth: 0 },
];
const flat3 = [
  { kind: 'inst', id: 'i1', depth: 0 },
  { kind: 'inst', id: 'i2', depth: 0 },
  { kind: 'inst', id: 'i3', depth: 0 },
  { kind: 'inst', id: 'i7', depth: 0 },
  { kind: 'inst', id: 'i8', depth: 0 },
];
const pats = [
  { id: 'a1', source: 'i1', copies: ['i2', 'i3'], name: 'Pattern A' },
  { id: 'a2', source: 'i99', copies: ['i1'], name: 'Missing' },
];
const patsMissingCopy = [{ id: 'a1', source: 'i1', copies: ['i2', 'i99'], name: 'Pattern A' }];
const groups = [
  { id: 'g1', parts: ['i1', 'i2'], name: 'Rigid A' },
  { id: 'g2', parts: ['i3', 'i99'], name: 'Bad' },
  { id: 'g3', parts: [], name: 'Empty' },
];
const groupOne = [{ id: 'g4', parts: ['i8'], name: 'One' }];

const out = {};
out.familyName = [
  'Injector bolt (12)', 'Injector bolt<2>', 'Injector bolt (12) ', 'M8 x 20', '  (3)', 'A (1234567)',
  'A (123456)', 'A <1>', 'A(2)  x', '', '   ', 'Bolt (2) (3)', 'Bolt\u00a0<2>', 'Bolt\t(2)\n', 'Bolt (0)',
  'Bolt (000000)', 'Bolt (0000000)', 'Bolt <>', 'Bolt ( 2 )',
].map((s) => T.familyName(s));

out.rows1 = T.asmRows(flat1, names, {});
out.rows1SubClosed = T.asmRows(flat1, names, { flipped: new Set(['s1']) });
out.rows1FamilyOpen = T.asmRows(flat1, names, { flipped: new Set(['fam:s1:Injector bolt']) });
out.rows1BothFlips = T.asmRows(flat1, names, { flipped: new Set(['s1', 'fam:s1:Injector bolt']) });
out.rows1QueryInjector = T.asmRows(flat1, names, { query: ' injector ' });
out.rows1QueryBolt = T.asmRows(flat1, names, { query: 'BOLT' });
out.rows1QueryNone = T.asmRows(flat1, names, { query: 'zzz' });
out.rows1QueryNut = T.asmRows(flat1, names, { query: 'nut', flipped: new Set(['s1']) });

out.rows2 = T.asmRows(flat2, names, { patterns: pats });
out.rows2Closed = T.asmRows(flat2, names, { patterns: pats, flipped: new Set(['a1']) });
out.rows2QueryWasher = T.asmRows(flat2, names, { patterns: pats, query: 'wash' });
out.rows2QueryBolt = T.asmRows(flat2, names, { patterns: pats, query: 'bolt' });
out.rows2PatternMissingCopy = T.asmRows(flat2, names, { patterns: patsMissingCopy });

out.rows3 = T.asmRows(flat3, names, { groups });
out.rows3Closed = T.asmRows(flat3, names, { groups, flipped: new Set(['g1']) });
out.rows3QueryBolt = T.asmRows(flat3, names, { groups, query: 'bolt' });
out.rows3One = T.asmRows(flat3, names, { groups: groupOne });
out.rows3Both = T.asmRows(flat3, names, { patterns: pats, groups });

out.empty = T.asmRows([], names, {});

out.reveal = [
  [...T.revealFlips(flat1, names, 'i4', new Set(['s1']))].sort(),
  [...T.revealFlips(flat1, names, 'i4', new Set(['s1', 'fam:s1:Injector bolt']))].sort(),
  [...T.revealFlips(flat1, names, 'i1', new Set(['s1', 's2']))].sort(),
  [...T.revealFlips(flat1, names, 'i1', new Set(['s1', 's2', 'x']))].sort(),
  [...T.revealFlips(flat1, names, 'nope', new Set(['s1']))].sort(),
  [...T.revealFlips(flat2, names, 'i2', new Set(['a1']), pats)].sort(),
  [...T.revealFlips(flat2, names, 'i2', new Set(['a1', 'keep']), pats)].sort(),
  [...T.revealFlips(flat3, names, 'i2', new Set(['g1', 'x']), null, groups)].sort(),
  [...T.revealFlips(flat3, names, 'i8', new Set(), null, groups)].sort(),
  [...T.revealFlips(flat3, names, 'i8', new Set(), null, groupOne)].sort(),
  [...T.revealFlips([], names, 'i1', new Set(['s1']))].sort(),
];

for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
