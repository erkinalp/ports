// The Node oracle for the rest of `part-notes.js` (resolveNotes, resolveItems, resolveAsmNotes, partNotesIn, onLabel,
// notesCsv): prints the FNV-1a 64 hash of each case the Rust test `notes_resolve_and_tables_match_the_js_under_node` compares.
//   node tests/asm_notes_resolve_oracle.mjs /path/to/js-apps/partcraft/app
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
const PN = await import(new URL('part-notes.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const regen = {
  faces: [
    { name: 'f1.side', at: [0, 0, 0], type: 'plane', area: 100, n: [0, 0, 1] },
    { name: 'f2.top', at: [5, 5, 5], type: 'plane', area: 25, n: [0, 0, 1] },
    { name: 'f1.top', at: [100, 0, 0], type: 'plane', area: 10, n: [1, 0, 0] },
  ],
  edges: [
    { faces: ['F1', 'F2'], at: [0, 0, 0], a: [0, 0, 0], b: [10, 0, 0], len: 10, type: 'line' },
  ],
};
const part = {
  features: [
    { id: 'f1', name: 'Base', type: 'sketch', sketch: { entities: [{ id: 'e1' }], texts: [{ id: 't1' }] } },
    { id: 'f2', name: 'Top', type: 'extrude' },
    { id: 'f3', name: 'Sketch2', type: 'sketch', sketch: { entities: [] } },
    { id: 'f4', type: 'extrude' },
  ],
};
const onFace = (name, at = [0, 0, 0]) => ({ kind: 'face', ref: { name, at } });
const note = (id, extra) => ({ id, n: 1, text: 't', on: onFace('f1.side'), at: [0, 0, 0], by: '', date: '', done: false, lost: false, ...extra });
const notesBase = () => [
  note('n1', { n: 1, at: [0.4, 0, 0] }),
  note('n2', { n: 2, on: onFace('f2.top', [5, 5, 5]), at: [0, 0, 0] }),
  note('n3', { n: 3, on: onFace('f9.side'), lost: false }),
  note('n4', { n: 4, on: onFace('f9.side'), lost: true }),
  note('n5', { n: 5, on: { kind: 'edge', ref: { kind: 'edge', name: 'F1|F2', faces: ['F1', 'F2'], at: [0, 0, 0] } }, at: [2, 3, 0] }),
  note('n6', { n: 6, on: { kind: 'point', ref: { kind: 'vertex', name: 'F1|F2', at: [0, 0, 0] } }, at: [0, 0, 0] }),
  note('n7', { n: 7, on: { kind: 'sketch', ref: { feature: 'f1', item: 'e1' } } }),
  note('n8', { n: 8, on: { kind: 'sketch', ref: { feature: 'f3', item: 'x' } } }),
  note('n9', { n: 9, on: { kind: 'sketch', ref: { feature: 'f9' } } }),
  note('n10', { n: 10, on: { kind: 'face', ref: { name: 'f1.side', at: [0, 0, 0] }, inst: 'i1' } }),
  note('n11', { n: 11, on: onFace('f1.side', [100, 0, 0]), at: [50, 0, 0], lost: true }),
];
const out = {};
out.resolve = (() => {
  const p = { ...part, notes: notesBase() };
  const changed = PN.resolveNotes(p, regen);
  return { changed, notes: p.notes };
})();
out.resolveOnly = (() => {
  const p = { ...part, notes: notesBase() };
  const changed = PN.resolveNotes(p, regen, [p.notes[1], p.notes[2]]);
  return { changed, notes: p.notes };
})();
out.resolveNoRegen = (() => {
  const p = { ...part, notes: notesBase() };
  const changed = PN.resolveNotes(p, null);
  return { changed, notes: p.notes };
})();
out.resolveNoNames = (() => {
  const p = { ...part, notes: notesBase() };
  const changed = PN.resolveNotes(p, { faces: [], edges: [] });
  return { changed, notes: p.notes };
})();
out.resolveEmpty = (() => {
  const empty = {};
  return { a: PN.resolveNotes(empty, regen), b: PN.resolveNotes({ ...part, notes: [] }, regen), c: PN.resolveItems({}, [], regen) };
})();
out.items = (() => {
  const own = [
    { on: onFace('f2.top', [5, 5, 5]), at: [0, 0, 0], lost: false },
    { on: onFace('f9.x'), at: [0, 0, 0], lost: false },
    { on: { kind: 'sketch', ref: { feature: 'f1', item: 'e1' } }, at: [0, 0, 0], lost: true },
    { on: onFace('f1.side'), at: [0.4, 0, 0], lost: 1 },
  ];
  const changed = PN.resolveItems(part, own, regen);
  const own2 = clone(own);
  const changed2 = PN.resolveItems(part, own2, regen, [own2[1], own2[3]]);
  return { changed, own, changed2, own2 };
})();
const asmBuilds = (id) => {
  if (id === 'i1') return { part, regen };
  if (id === 'i3') return { part, regen: null };
  if (id === 'i4') return { part, regen: { faces: [] } };
  return null;
};
const asmNotes = () => [
  note('a1', { n: 1, at: [0.4, 0, 0], on: { ...onFace('f1.side'), inst: 'i1' } }),
  note('a2', { n: 2, at: [0, 0, 0], on: { ...onFace('f2.top', [5, 5, 5]), inst: 'i1' } }),
  note('a3', { n: 3, on: { ...onFace('f9.side'), inst: 'i1' } }),
  note('a4', { n: 4, on: { ...onFace('f1.side'), inst: 'i9' } }),
  note('a5', { n: 5 }),
  note('a6', { n: 6, on: { kind: 'sketch', ref: { feature: 'f3', item: 'x' }, inst: 'i1' } }),
  note('a7', { n: 7, on: { kind: 'sketch', ref: { feature: 'f1', item: 'e1' }, inst: 'i1' } }),
  note('a8', { n: 8, on: { ...onFace('f1.side'), inst: 'i3' } }),
  note('a9', { n: 9, on: { ...onFace('f1.side'), inst: 'i4' } }),
  note('a10', { n: 10, lost: true, on: { ...onFace('f1.side'), inst: 'i1' } }),
  note('a11', { n: 11, at: [5, 0, 7], on: { ...onFace('f1.side', [0, 0, 0]), inst: 'i1' } }),
];
out.asmNotes = (() => {
  const asm = { notes: asmNotes() };
  const changed = PN.resolveAsmNotes(asm, asmBuilds);
  const asm2 = { notes: asmNotes() };
  const changed2 = PN.resolveAsmNotes(asm2, asmBuilds, [asm2.notes[1], asm2.notes[3]]);
  const asm3 = { notes: [] };
  const changed3 = PN.resolveAsmNotes(asm3, asmBuilds);
  return { changed, asm, changed2, asm2, changed3, asm3 };
})();
const partNotes = (partObj) => {
  const a = {
    parts: {
      p1: { name: 'P1', part: { ...partObj, notes: [note('n1', { n: 1, text: 'one', by: 'me', date: '2026-12-07' }), note('n2', { n: 2, text: 'two', on: { kind: 'sketch', ref: { feature: 'f1', item: 'e1' } } })] } },
      p2: { name: 'P2', part: { ...partObj, notes: [note('m1', { n: 1, text: 'p2 note' })] } },
      p3: { name: 'P3', part: partObj },
    },
    instances: [{ id: 'i1', part: 'p1', name: 'A<1>' }, { id: 'i2', part: 'p2', name: '' }, { id: 'i3', part: 'p3', name: 'C<1>' }],
    seq: 10,
  };
  return PN.partNotesIn(a);
};
out.partNotes = partNotes(part);
out.onLabel = [
  PN.onLabel(part, note('l1', { on: onFace('f1.side') })),
  PN.onLabel(part, note('l2', { on: onFace('f2.top') })),
  PN.onLabel(part, note('l3', { on: onFace('f4.side') })),
  PN.onLabel(part, note('l4', { on: onFace('f9.side') })),
  PN.onLabel(part, note('l5', { on: { kind: 'edge', ref: { kind: 'edge', name: 'f1.side|f2.top', faces: ['f1.side', 'f2.top'], at: [0, 0, 0] } } })),
  PN.onLabel(part, note('l6', { on: { kind: 'edge', ref: { kind: 'edge', name: 'x|y', faces: ['x', 'y'], at: [0, 0, 0] } } })),
  PN.onLabel(part, note('l7', { on: { kind: 'point', ref: { kind: 'vertex', name: 'f2.top', at: [0, 0, 0] } } })),
  PN.onLabel(part, note('l8', { on: { kind: 'sketch', ref: { feature: 'f1' } } })),
  PN.onLabel(part, note('l9', { on: { kind: 'sketch', ref: { feature: 'f9' } } })),
];
out.csv = (() => {
  const p = { notes: [
    note('n1', { n: 2, text: '=SUM(A1)', by: 'Ali', date: '2026-12-07' }),
    note('n2', { n: 1, text: 'a, "b"\nc', on: { kind: 'sketch', ref: { feature: 'f1' } }, done: true }),
    note('n3', { n: 3, text: 'x', on: { kind: 'point', ref: { kind: 'vertex', name: 'f2.top', at: [0, 0, 0] } }, lost: true }),
  ] };
  const extra = [
    { ...note('n9', { n: 9, text: 'extra', by: 'B', date: 'd' }), partName: 'Lid', label: 'Lid: own', n: 4 },
    note('n10', { n: 2, text: 'same number', by: 'C' }),
  ];
  return PN.notesCsv(p, extra);
})();
out.csvEmpty = PN.notesCsv({});
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
