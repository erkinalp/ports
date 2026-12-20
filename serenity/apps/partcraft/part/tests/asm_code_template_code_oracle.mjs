// The Node oracle for `code_template` code reading / writing (code-template.js flatFields, readCode, writeCode,
// matchCode, readCodePart): prints the FNV-1a 64 hash of each case the Rust test
// `code_template_code_matches_the_js_under_node` compares.
//   node tests/asm_code_template_code_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const CT = await import(new URL('code-template.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const base = (fields, extra = {}) => ({ name: 'T', target: { kind: 'standard', family: 'bolt' }, fields, ...extra });
const T1 = base([
  { kind: 'text', text: 'M' },
  { kind: 'number', sets: 'd', min: 1, max: 20, scale: 0.1, decimals: 2, digits: 2 },
  { kind: 'text', text: ' ' },
  { kind: 'choice', sets: 'len', options: [{ code: 'L', value: 10 }, { code: 'LL', value: 20 }, { code: 's', value: 'short' }] },
  { kind: 'group', optional: true, fields: [{ kind: 'text', text: '-' }, { kind: 'number', sets: 'w', min: 0, max: 100, step: 0.5 }] },
]);
const T2 = base([
  { kind: 'text', text: 'H' },
  { kind: 'choice', sets: 'x', options: [{ code: 'A', value: 1 }, { code: 'AB', value: 2 }] },
  { kind: 'text', text: 'B' },
]);
const T3 = base([{ kind: 'number', sets: 'n', scale: 0.5 }, { kind: 'text', text: '!' }], { spaces: 'strict', caseSensitive: true });
const T4 = base([{ kind: 'group', optional: false, fields: [{ kind: 'text', text: '+' }, { kind: 'number', sets: 'k' }] }, { kind: 'choice', sets: 'c', options: [{ code: 'on', value: true }] }]);
const out = {};
out.flat = [
  CT.flatFields(T1).map((f) => [f.kind, f.sets ?? f.text ?? null]),
  CT.flatFields(T2).map((f) => [f.kind, f.sets ?? f.text ?? null]),
];
const rc = (tpl, code) => CT.readCode(tpl, code);
out.read = [
  rc(T1, 'M10 LL'), rc(T1, 'M10 LL-25.5'), rc(T1, 'M10 LL-w'), rc(T1, 'M10 s'), rc(T1, 'M10 L'), rc(T1, 'M10 L-0'),
  rc(T1, 'm10 ll-0'), rc(T1, 'M10  LL'), rc(T1, 'M10LL'), rc(T1, ' M10 LL '), rc(T1, 'M10 LL-x'), rc(T1, 'M10 LL-101'),
  rc(T1, 'M10 LL-1.2'), rc(T2, 'HAB'), rc(T2, 'HAB'), rc(T2, 'HAA'), rc(T2, 'HX'), rc(T3, '6!'), rc(T3, ' 6!'), rc(T3, '6!'), rc(T3, 'x!'),
  rc(T4, '+4on'), rc(T4, '+4off'), rc(T4, 'on'), rc(T1, ''), rc(T1, null), rc(T1, 'x'.repeat(801)), rc(JSON.stringify(T1), 'M10 LL'),
  rc(T1, 'M10 LL '), rc(T1, 'M1.5 s'), rc(T1, 'M0 s'), rc(T1, 'M20.1 s'),
];
out.write = [
  CT.writeCode(T1, { d: 12, len: 10 }), CT.writeCode(T1, { d: 12.34, len: 'short', w: 25.5 }), CT.writeCode(T1, { d: 5, len: 20, w: 0 }),
  CT.writeCode(T1, { d: 99, len: 10 }), CT.writeCode(T1, { d: 0.5, len: 10 }), CT.writeCode(T1, { d: 12.3, len: 10 }),
  CT.writeCode(T1, { d: 12, len: 15 }), CT.writeCode(T1, { len: 10 }), CT.writeCode(T1, { d: 12, len: 10, w: 'x' }),
  CT.writeCode(T1, { d: 7, len: 20, w: 5.5 }), CT.writeCode(T2, { x: 1 }), CT.writeCode(T2, { x: 3 }),
  CT.writeCode(T3, { n: 6 }), CT.writeCode(T3, { n: '6' }), CT.writeCode(T4, { k: 5, c: true }), CT.writeCode(T4, { c: true }),
  CT.writeCode(T4, { k: 5, c: 'no' }), CT.writeCode(JSON.stringify(T1), { d: 12, len: 10 }),
  CT.writeCode(T1, { d: -3, len: 10 }), CT.writeCode(T1, { d: 12.3456, len: 20 }),
];
out.match = [
  CT.matchCode([T1, T2, T3, T4], 'M10 LL'),
  CT.matchCode([T1, T2, T3], 'HAB'),
  CT.matchCode([T1, T2], 'zz'),
  CT.matchCode([T3, T1], '6!'),
  CT.matchCode([T1, T4], '+4on'),
];
const goodTpl = CT.checkTemplate(T1).template;
out.part = [
  CT.readCodePart(null), CT.readCodePart([]), CT.readCodePart({}), CT.readCodePart({ code: 'M10 LL' }),
  CT.readCodePart({ code: 'x'.repeat(201), template: T1 }), CT.readCodePart({ code: 'M10 LL', template: { name: 'bad' } }),
  CT.readCodePart({ code: 'M10 LL', template: T1 }),
  CT.readCodePart({ code: 'M10 LL', template: T1, values: { d: 1, len: '10', bad: 1, '1x': 2, x: true, y: null, z: 'x'.repeat(201), ok: 'yes' } }),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
