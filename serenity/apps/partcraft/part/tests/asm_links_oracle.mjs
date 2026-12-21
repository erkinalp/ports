// The Node oracle for the `asm-links.js` core (`fileHash`, `linkOf`, `isEdited`, `listLinks`, `touchLink`, `breakLink`,
// `seenOf`): prints the FNV-1a 64 hash of each case the Rust test `link_core_matches_the_js_under_node` compares.
//   node tests/asm_links_oracle.mjs /path/to/js-apps/partcraft/app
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
const L = await import(new URL('asm-links.js', appDir).href);
const P = await import(new URL('part.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const out = {};
const part1 = P.newPart('P1');
const part2 = P.newPart('P2');
const part3 = P.newPart('P1');
const h1 = L.fileHash(part1), h2 = L.fileHash(part2), h3 = L.fileHash(part3);
out.hashes = [h1, h2, h3, /^[0-9a-f]{16}$/.test(h1)];
out.links = (() => {
  const asm = { parts: { p1: { name: 'A', part: part1, link: { file: 'a.part', hash: '1111111111111111' } }, p2: { name: 'B', part: part2 }, p3: { name: 'C', part: part1, link: null } } };
  return [L.linkOf(asm, 'p1'), L.linkOf(asm, 'p2'), L.linkOf(asm, 'p3'), L.linkOf(asm, 'p9')];
})();
out.edited = (() => {
  const mk = (local) => ({ parts: { p1: { name: 'A', part: part1, link: { file: 'a', hash: '1111111111111111', ...(local !== undefined ? { local } : {}) } } } });
  return [
    L.isEdited(mk(h1), 'p1'), L.isEdited(mk('ffffffffffffffff'), 'p1'), L.isEdited(mk(undefined), 'p1'), L.isEdited(mk(h2), 'p2'),
    L.isEdited({ parts: { p1: { name: 'A', part: part1 } } }, 'p1'), L.isEdited({ parts: {} }, 'p9'),
  ];
})();
const listAsm = {
  parts: {
    p1: { name: 'A', part: part1, link: { file: 'a.part', hash: '1111111111111111', local: h1 } },
    p2: { name: 'A2', part: part2, link: { file: 'a.part', hash: '2222222222222222', local: 'ffffffffffffffff' } },
    p3: { name: 'B', part: part3, link: { file: 'b.part', hash: '3333333333333333' } },
    p4: { name: 'C', part: part1 },
    p5: { name: 'D', part: part1, link: { file: 'c.part', hash: '4444444444444444' } },
    p6: { name: 'E', part: part1, link: { file: 'd.part', hash: '5555555555555555' } },
  },
  instances: [
    { id: 'i1', part: 'p1' }, { id: 'i2', part: 'p1' }, { id: 'i3', part: 'p2' }, { id: 'i4', part: 'p3' }, { id: 'i5', part: 'p1' },
    { id: 'i6', part: 'p4' }, { id: 'i7', part: 'p3' }, { id: 'i8', part: 'p5' },
  ],
};
out.listNoSeen = L.listLinks(listAsm);
const seen = new Map([
  ['a.part', { hash: '1111111111111111' }],
  ['b.part', { denied: true }],
  ['c.part', { missing: true }],
  ['d.part', { denied: true, missing: true }],
]);
out.listSeen = L.listLinks(listAsm, seen);
out.listEmpty = L.listLinks({ parts: {}, instances: [] }, new Map());
const links2 = new Map([['a.part', { hash: '2222222222222222' }]]);
out.listOther = L.listLinks({ parts: { p1: { name: 'A', part: part1, link: { file: 'a.part', hash: '1111111111111111' } }, p2: { name: 'A2', part: part2, link: { file: 'a.part', hash: '2222222222222222' } } }, instances: [{ id: 'i1', part: 'p1' }] }, links2);
out.touch = (() => {
  const asm = { parts: { p1: { name: 'A', part: part1, link: { file: 'old.part', hash: '1111111111111111', local: '1111111111111111', at: 't0', size: 10 } } } };
  const l0 = clone(asm.parts.p1.link);
  L.touchLink(asm, 'p1', part1, { file: 'new.part' });
  const l1 = clone(asm.parts.p1.link);
  L.touchLink(asm, 'p1', part1, { size: 20 });
  const l2 = clone(asm.parts.p1.link);
  L.touchLink(asm, 'p1', part1, { at: 'x' });
  const l3 = clone(asm.parts.p1.link);
  L.touchLink(asm, 'p1', part1, { file: null, size: null, at: null });
  const l4 = clone(asm.parts.p1.link);
  L.touchLink(asm, 'p1', part1, { file: 'n'.repeat(400), at: 'a'.repeat(60), size: '5' });
  const l5 = clone(asm.parts.p1.link);
  const empty = { parts: { p1: { name: 'A', part: part1, link: { file: 'f', hash: '1111111111111111' } } } };
  L.touchLink(empty, 'p1', part1, {});
  return [l0, l1, l2, l3, l4, l5, empty.parts.p1.link];
})();
out.break = (() => {
  const asm = { parts: { p1: { name: 'A', part: part1, link: { file: 'a.part', hash: '1111111111111111' } }, p2: { name: 'B', part: part2 }, p3: { name: 'C', part: part1, link: null } } };
  const b1 = L.breakLink(asm, 'p1');
  const a1 = clone(asm);
  const b2 = L.breakLink(asm, 'p2');
  const b3 = L.breakLink(asm, 'p3');
  const b4 = L.breakLink(asm, 'p9');
  return { b1, a1, b2, b3, b4, asm };
})();
out.seen = (() => {
  const text = P.toJSON(part1);
  return [L.seenOf(text), L.seenOf('not json'), L.seenOf('{"format":"x"}'), L.seenOf('null'), L.seenOf(null), L.seenOf('[]')];
})();
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
