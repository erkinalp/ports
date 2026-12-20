// The Node oracle for the part-notes editing helpers (part-notes.js byId, addNote, editNote, addReply, removeNote,
// renumber, counts, stateOf, filtered): prints the FNV-1a 64 hash of each case the Rust test
// `note_editing_matches_the_js_under_node` compares.
//   node tests/asm_notes_edit_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const PN = await import(new URL('part-notes.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = h & 0xffffffffffffffffn;
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const on = () => ({ kind: 'face', ref: { name: 'f1.side', at: [0, 0, 0] } });
const note = (id, n, extra = {}) => ({ id, n, text: 'T' + n, on: on(), at: [n, 0, 0], by: 'me', date: '2026-12-07', done: false, lost: false, ...extra });
const part = () => ({ format: 'partcraft-part', notes: [note('n1', 1), note('n2', 2, { done: true }), note('n3', 3, { lost: true, replies: [{ text: 'old', by: 'a', date: '2026-12-07T14:03:00Z' }] })] });
const out = {};
out.byId = (() => {
  const p = part();
  return [PN.byId(p, 'n2'), PN.byId(p, 3), PN.byId(p, 'n9'), PN.byId({}, 'n1')];
})();
out.add = (() => {
  const p = part();
  const a1 = PN.addNote(p, { text: '  hi  ', on: on(), at: [1.23456789, 2, 3], by: 'm\u0001e', date: '2026-12-08' });
  const p2 = clone(p);
  const a2 = PN.addNote(p2, { text: 'with ai', on: { kind: 'edge', ref: { name: 'a|b', faces: ['a', 'b'], at: [0, 0, 0] }, inst: 'i1' }, at: [0, 0, 0], ai: true, date: '2026-12-08' });
  const errs = [
    PN.addNote(p2, { text: '   ', on: on(), at: [0, 0, 0] }),
    PN.addNote(p2, { text: 'x', on: null, at: [0, 0, 0] }),
    PN.addNote(p2, { text: 'x', on: on(), at: [0, 0] }),
    PN.addNote({ notes: Array.from({ length: 2000 }, (_, i) => note('n' + (i + 1), i + 1)) }, { text: 'x', on: on(), at: [0, 0, 0] }),
  ];
  return { p, a1, p2, a2, errs, ren: (() => { const q = { notes: [note('n1', 1), note('n2', 2), note('n3', 3), note('n4', 4)] }; const a = PN.addNote(q, { text: 'r', on: on(), at: [0, 0, 0], date: '2026-12-08' }); return { a, q }; })() };
})();
out.edit = (() => {
  const p = part();
  const e1 = PN.editNote(p, 'n1', { text: '  new  ', done: 1, ai: true });
  const e2 = PN.editNote(p, 2, { text: 'x', done: 0 });
  const e3 = PN.editNote(p, 'n1', { ai: false });
  const errs = [
    PN.editNote(p, 'n1', { text: '   ' }), PN.editNote(p, 'n9', { text: 'x' }), PN.editNote(p, 'n1', { text: null }),
    PN.editNote(p, 'n2', { done: null }), PN.editNote(p, 'n2', { ai: 1 }),
  ];
  return { p, e1, e2, e3, errs };
})();
out.reply = (() => {
  const p = part();
  const r1 = PN.addReply(p, 'n1', { text: '  answer  ', by: 'b\u0001', date: '2026-12-08T10:20:30Z' });
  const r2 = PN.addReply(p, 'n3', { text: 'second', by: 'c', date: '2026-12-08T10:20:30.500Z' });
  const errs = [PN.addReply(p, 'n1', { text: '  ' }), PN.addReply(p, 'n9', { text: 'x' })];
  const many = { notes: [note('n1', 1, { replies: Array.from({ length: 20 }, (_, i) => ({ text: 'r' + i })) })] };
  return { p, r1, r2, errs, full: PN.addReply(many, 'n1', { text: 'x' }), many };
})();
out.remove = (() => {
  const p = part();
  const ok1 = PN.removeNote(p, 'n2');
  const ok2 = PN.removeNote(p, 'n9');
  const p2 = { notes: [note('n1', 1)] };
  const ok3 = PN.removeNote(p2, 'n1');
  const p3 = part();
  const ok4 = PN.removeNote(p3, 3);
  return { p, ok1, ok2, p2, ok3, hasKey2: Object.prototype.hasOwnProperty.call(p2, 'notes'), p3, ok4 };
})();
out.renumber = (() => {
  const p = { notes: [note('n1', 5), note('n2', 2), note('n3', 8), note('n4', 2)] };
  const n = PN.renumber(p);
  return { n, p, empty: PN.renumber({}) };
})();
out.counts = (() => {
  const p = part();
  return [
    PN.counts({}), PN.counts(p), PN.counts(p, [{ done: true }, { lost: true }, { done: true, lost: true }, {}]),
    [PN.stateOf(note('a', 1)), PN.stateOf(note('a', 1, { done: true })), PN.stateOf(note('a', 1, { done: true, lost: true })), PN.stateOf({ lost: 1 })],
  ];
})();
out.filtered = (() => {
  const p = {
    notes: [
      note('n1', 3, { text: 'Bolt hole', by: 'Ali', partName: 'Plate' }),
      note('n2', 1, { text: 'Check bolt', by: 'Me', done: true, partName: 'Base' }),
      note('n3', 2, { text: 'Lost note', by: 'Z', lost: true }),
      note('n4', 4, { text: 'other', by: 'B', partName: 'plate' }),
    ],
  };
  const extra = [note('e1', 9, { text: 'Bolt extra', by: 'X', partName: 'Plate' }), note('e2', 8, { text: 'nope' })];
  return [
    PN.filtered(p), PN.filtered(p, { filter: 'open' }), PN.filtered(p, { filter: 'done' }), PN.filtered(p, { filter: 'lost' }),
    PN.filtered(p, { query: 'BOLT' }), PN.filtered(p, { query: 'ali' }), PN.filtered(p, { query: 'plate' }), PN.filtered(p, { query: '3' }),
    PN.filtered(p, { query: '  bolt  ', filter: 'open' }), PN.filtered(p, { filter: 'all', extra }),
    PN.filtered(p, { filter: 'open', query: 'bolt', extra }), PN.filtered(p, { filter: 'bad' }), PN.filtered(p, { filter: null }), PN.filtered({}),
  ];
})();
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
