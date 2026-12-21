// The Node oracle for `part_notes` (part-notes.js cleanOn, cleanNotes, cleanAsmNotes) and `topo_refs` (cleanRef):
// prints the FNV-1a 64 hash of each case the Rust test `notes_match_the_js_under_node` compares.
//   node tests/asm_notes_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const PN = await import(new URL('part-notes.js', appDir).href);
const TR = await import(new URL('topo-refs.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.consts = { MAX_TEXT: PN.MAX_TEXT, MAX_NOTES: PN.MAX_NOTES, MAX_REPLIES: PN.MAX_REPLIES, KINDS: PN.KINDS };
out.cleanRef = [
  TR.cleanRef('face', { name: 'f1.side', at: [1, 2, 3] }), TR.cleanRef('face', { kind: 'face', name: 'f1.side', at: [1.12345678, 2, 3] }),
  TR.cleanRef('face', { kind: 'edge', name: 'f1.side', at: [1, 2, 3] }), TR.cleanRef('face', { name: 'f1.side' }), TR.cleanRef('face', { name: 'bad name', at: [1, 2, 3] }),
  TR.cleanRef('face', { name: 'f1.side', at: [1, 2, 1e8] }), TR.cleanRef('edge', { name: 'a|b', faces: ['b', 'a'], at: [0, 1, 2] }),
  TR.cleanRef('edge', { kind: 'edge', name: 'a|b', faces: ['a', 'b'], at: [0, 1, 2] }), TR.cleanRef('edge', { name: 'a|c', faces: ['a', 'b'], at: [0, 1, 2] }),
  TR.cleanRef('edge', { name: 'a', faces: ['a'], at: [0, 1, 2] }), TR.cleanRef('vertex', { kind: 'vertex', name: 'a|b|c', at: [1, 2, 3] }),
  TR.cleanRef('vertex', { name: 'a|b', at: [1, 2, 3] }), TR.cleanRef('vertex', []), TR.cleanRef('vertex', null), TR.cleanRef('bad', { name: 'a', at: [1, 2, 3] }),
  TR.cleanRef('face', { name: 'x'.repeat(401), at: [1, 2, 3] }), TR.cleanRef('face', { name: 'f1.end@~f2#3:l4', at: [-0.0000001, 0, 0] }),
];
out.on = [
  PN.cleanOn(null), PN.cleanOn([]), PN.cleanOn('x'), PN.cleanOn({ kind: 'bad', ref: { name: 'a', at: [1, 2, 3] } }),
  PN.cleanOn({ kind: 'face' }), PN.cleanOn({ kind: 'face', ref: 'x' }), PN.cleanOn({ kind: 'face', ref: [] }),
  PN.cleanOn({ kind: 'face', ref: { name: 'f1.side', at: [1, 2, 3] }, inst: 'i2' }),
  PN.cleanOn({ kind: 'face', ref: { name: 'f1.side', at: [1, 2, 3] }, inst: 5 }),
  PN.cleanOn({ kind: 'face', ref: { name: 'f1.side', at: [1, 2, 3] }, inst: '' }),
  PN.cleanOn({ kind: 'face', ref: { name: 'f1.side', at: [1, 2, 3] }, inst: 'x'.repeat(50) }),
  PN.cleanOn({ kind: 'edge', ref: { name: 'a|b', faces: ['b', 'a'], at: [1, 2, 3] } }),
  PN.cleanOn({ kind: 'edge', ref: { name: 'a|b', faces: ['a', 'b'], at: [1, 2, 3] }, inst: 'i1' }),
  PN.cleanOn({ kind: 'edge', ref: { name: 'bad', faces: ['a', 'b'], at: [1, 2, 3] } }),
  PN.cleanOn({ kind: 'point', ref: { kind: 'vertex', name: 'a|b', at: [1, 2, 3] } }),
  PN.cleanOn({ kind: 'point', ref: { name: 'a|b', at: [1, 2, 3] } }),
  PN.cleanOn({ kind: 'sketch', ref: { feature: 'f12' } }), PN.cleanOn({ kind: 'sketch', ref: { feature: 'x1' } }),
  PN.cleanOn({ kind: 'sketch', ref: { feature: 'f', item: 'e1' } }), PN.cleanOn({ kind: 'sketch', ref: { feature: 'f12', item: 'e-1.a_b' } }),
  PN.cleanOn({ kind: 'sketch', ref: { feature: 'f12', item: 'bad item' } }), PN.cleanOn({ kind: 'sketch', ref: { feature: 'f12', item: 'x'.repeat(41) } }),
  PN.cleanOn({ kind: 'sketch', ref: { feature: 'f12' }, inst: 'i9' }),
];
const note = (extra) => ({ id: 'n1', n: 1, text: 'hello', on: { kind: 'face', ref: { name: 'f1.side', at: [0, 0, 0] } }, at: [1, 2, 3], by: 'me', date: '2026-12-07', ...extra });
out.notes = [
  PN.cleanNotes(null), PN.cleanNotes({}), PN.cleanNotes([]),
  PN.cleanNotes([note(), note({ id: 'n2', n: 2, text: 'a\u0001b\u000bc\td\ne', done: 1, lost: 'x', ai: true, at: [1.23456789, -0.0000001, 3], by: 'm\u0000e', date: 'bad' })]),
  PN.cleanNotes([note({ id: 'bad id!', n: 0 }), note({ id: 'n1', n: 1 }), note({ id: 'x'.repeat(25), n: 1.5 }), note({ id: 'n1', n: 2 })]),
  PN.cleanNotes([
    note({ id: null, n: null }), note({ id: 'n2', n: 2 }), note({ id: null, n: null }),
    note({ id: 'n4', n: 2 }), note({ id: 'n4', n: null }),
  ]),
  PN.cleanNotes([note({ on: null }), note({ text: 5 }), note({ at: [1, 2] }), null, 'x', note({ on: { kind: 'sketch', ref: { feature: 'f5', item: 'e2' } }, inst: 'i3' })]),
  PN.cleanNotes([note({ replies: [{ text: 'r1', by: 'a', date: '2026-12-07T14:03:00Z' }, { text: '', by: 'b' }, { text: 5 }, null, { text: 'r\u00022', date: 'bad' }] })]),
  PN.cleanNotes([note({ replies: Array.from({ length: 25 }, (_, i) => ({ text: 'r' + i })) })]),
  PN.cleanNotes([note({ ai: 1, id: '_a-b', n: 7, done: 0, lost: 0 }), note({ id: '-', n: 3, text: '' })]),
];
out.asmNotes = PN.cleanAsmNotes([
  note({ on: { kind: 'face', ref: { name: 'f1.side', at: [0, 0, 0] } } }),
  note({ id: 'n2', n: 2, on: { kind: 'face', ref: { name: 'f1.side', at: [0, 0, 0] }, inst: 'i1' } }),
  note({ id: 'n3', n: 3, on: { kind: 'sketch', ref: { feature: 'f2' }, inst: '' } }),
  note({ id: 'n4', n: 4, on: { kind: 'sketch', ref: { feature: 'f2' }, inst: 'i2' } }),
]);
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
