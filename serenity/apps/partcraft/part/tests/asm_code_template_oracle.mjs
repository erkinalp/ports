// The Node oracle for `code_template` (code-template.js checkTemplate / readTemplates): prints the FNV-1a 64 hash of
// each case the Rust test `code_templates_match_the_js_under_node` compares. Run from the crate directory:
//   node tests/asm_code_template_oracle.mjs /path/to/js-apps/partcraft/app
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
const chk = (raw) => CT.checkTemplate(raw);
const base = (extra = {}) => ({ name: 'T', target: { kind: 'standard', family: 'bolt' }, fields: [{ kind: 'text', text: 'M' }], ...extra });
const out = {};
out.consts = { KIND: CT.KIND, TARGETS: CT.TARGETS, MAX_TEMPLATE: CT.MAX_TEMPLATE, MAX_FIELDS: CT.MAX_FIELDS, MAX_OPTIONS: CT.MAX_OPTIONS, MAX_CODE: CT.MAX_CODE, MAX_DEPTH: CT.MAX_DEPTH, MAX_TEMPLATES: CT.MAX_TEMPLATES };
out.top = [
  chk('x'), chk(' '.repeat(200001)), chk('not json'), chk('null'), chk('[]'), chk('"x"'), chk('123'),
  chk(null), chk(undefined), chk([]), chk('x'), chk(0), chk({}), chk(base()),
  chk({ ...base(), cadcraft: 'other' }), chk({ ...base(), cadcraft: 'part-code-template', v: 2 }), chk({ ...base(), v: 1 }),
  chk({ ...base(), name: undefined }), chk({ ...base(), name: '' }), chk({ ...base(), name: '   ' }), chk({ ...base(), name: 'x'.repeat(61) }),
  chk({ ...base(), target: null }), chk({ ...base(), target: {} }), chk({ ...base(), target: { kind: 'other' } }), chk({ ...base(), target: [] }),
  chk({ ...base(), target: { kind: 'standard' } }), chk({ ...base(), target: { kind: 'standard', family: 'Bolt' } }), chk({ ...base(), target: { kind: 'standard', family: '' } }),
  chk({ ...base(), target: { kind: 'standard', family: 'x'.repeat(31) } }),
  chk({ ...base(), target: { kind: 'generator' } }), chk({ ...base(), target: { kind: 'generator', generator: 'bad_x' } }),
  chk({ ...base(), target: { kind: 'generator', generator: 'gear-gen' } }), chk({ ...base(), target: { kind: 'generator', script: null } }),
  chk({ ...base(), target: { kind: 'generator', script: { text: 5 } } }), chk({ ...base(), target: { kind: 'generator', script: { text: 'x', lang: 'js' } } }),
  chk({ ...base(), target: { kind: 'generator', script: { text: 'x' } } }), chk({ ...base(), target: { kind: 'generator', script: { text: 'x', lang: 'craft' }, generator: 'g' } }),
  chk({ ...base(), target: { kind: 'generator', script: { text: 'x'.repeat(100001) } } }),
  chk({ ...base(), target: { kind: 'partfile' } }), chk({ ...base(), target: { kind: 'partfile', file: 'x'.repeat(201) } }),
  chk({ ...base(), target: { kind: 'partfile', file: 'a.cadpart' } }), chk({ ...base(), target: { kind: 'partfile', part: { a: 1, b: [2, 3] } } }),
  chk({ ...base(), target: { kind: 'partfile', part: 'part text' } }), chk({ ...base(), target: { kind: 'partfile', part: 5 } }),
  chk({ ...base(), target: { kind: 'partfile', part: 'x'.repeat(150001) } }),
  chk({ ...base(), fields: undefined }), chk({ ...base(), fields: [] }), chk({ ...base(), fields: {} }),
  chk('{"name":"T","target":{"kind":"standard","family":"bolt"},"fields":[{"kind":"text","text":"M"}]}'),
];
out.fields = (() => {
  const F = (f) => chk({ ...base(), fields: [f] });
  return {
    shape: [F(null), F([]), F(5), F('x'), F({}), F({ kind: 'other' }), F({ kind: 'text' }), F({ kind: 'text', text: '' }), F({ kind: 'text', text: 'x'.repeat(81) }), F({ kind: 'text', text: 'ok' })],
    number: [
      F({ kind: 'number', sets: '1bad' }), F({ kind: 'number', sets: 'x'.repeat(41) }), F({ kind: 'number', sets: 'a' }),
      F({ kind: 'number', sets: 'a', min: 'x' }), F({ kind: 'number', sets: 'a', max: true }), F({ kind: 'number', sets: 'a', step: 0 }), F({ kind: 'number', sets: 'a', scale: -1 }),
      F({ kind: 'number', sets: 'a', min: 5, max: 2 }), F({ kind: 'number', sets: 'a', decimals: 13 }), F({ kind: 'number', sets: 'a', digits: -1 }),
      F({ kind: 'number', sets: 'a', decimals: 1.5 }), F({ kind: 'number', sets: 'a', unit: 'x'.repeat(13) }), F({ kind: 'number', sets: 'a', unit: null }), F({ kind: 'number', sets: 'a', unit: '' }),
      F({ kind: 'number', sets: 'a', min: 0, max: 10, step: 0.5, scale: 2, decimals: 3, digits: 4, unit: 'mm' }),
      F({ kind: 'number', sets: '_A.b-9', min: -1, max: 0 }), F({ kind: 'number', sets: 'a', decimals: 0, digits: 12 }),
    ],
    choice: [
      F({ kind: 'choice', sets: 'a' }), F({ kind: 'choice', sets: 'a', options: [] }), F({ kind: 'choice', sets: 'a', options: {} }),
      F({ kind: 'choice', sets: 'a', options: [{ code: 'M', value: 6 }] }), F({ kind: 'choice', sets: 'a', options: [{ code: '', value: 6 }] }),
      F({ kind: 'choice', sets: 'a', options: [{ code: 'M', value: true }] }), F({ kind: 'choice', sets: 'a', options: [{ code: 'M', value: null }] }),
      F({ kind: 'choice', sets: 'a', options: [{ code: 'M', value: 6 }, { code: 'M', value: 8 }] }), F({ kind: 'choice', sets: 'a', options: [null] }),
      F({ kind: 'choice', sets: 'a', options: [{ code: 'M', value: 6 }, { code: 'MF', value: 'f' }, { code: 'X', value: 0 }] }),
    ],
    group: [
      F({ kind: 'group' }), F({ kind: 'group', fields: [] }), F({ kind: 'group', fields: [{ kind: 'text', text: 'a' }] }),
      F({ kind: 'group', optional: false, fields: [{ kind: 'text', text: 'a' }, { kind: 'number', sets: 'n' }] }),
      F({ kind: 'group', fields: [{ kind: 'group', fields: [{ kind: 'group', fields: [{ kind: 'group', fields: [{ kind: 'text', text: 'deep' }] }] }] }] }),
      F({ kind: 'group', fields: [{ kind: 'group', fields: [{ kind: 'text', text: 'b' }] }, { kind: 'group', fields: [{ kind: 'group', fields: [{ kind: 'text', text: 'c' }] }] }] }),
    ],
    tooMany: chk({ ...base(), fields: Array.from({ length: 61 }, () => ({ kind: 'text', text: 'x' })) }),
    text60: chk({ ...base(), fields: Array.from({ length: 60 }, () => ({ kind: 'text', text: 'x' })) }).ok,
    nestedShape: F({ kind: 'group', fields: [{ kind: 'number', sets: 'a' }, null] }),
  };
})();
const t1 = base({ name: '  Bolt M  ', spaces: 'strict', caseSensitive: true, target: { kind: 'generator', generator: 'g', script: { text: 'x', lang: 'craft' } }, fields: [{ kind: 'group', optional: true, fields: [{ kind: 'text', text: 'M' }, { kind: 'number', sets: 'd', min: 1, max: 10 }] }] });
out.readTemplates = [
  CT.readTemplates(null), CT.readTemplates({}), CT.readTemplates([]),
  CT.readTemplates([t1, base({ name: 'T' }), { name: 'Bad' }, t1, { ...base({ name: 'T' }), target: { kind: 'standard', family: 'nut' } }]),
  CT.readTemplates([...Array.from({ length: 45 }, (_, n) => base({ name: 'N' + n }))]),
  CT.readTemplates(['x', 5, null, '{"name":"S","target":{"kind":"partfile"},"fields":[{"kind":"text","text":"q"}]}']),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
