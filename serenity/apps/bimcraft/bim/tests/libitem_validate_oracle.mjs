// The Node oracle for `libitem` validate (libitem.js 0.16.0 `validateItem`, its kind-record validators and
// `checkDataBlock`) and `packver.js`: prints the JSON fixture `src/libitem_validate_oracle.json` on stdout. Run from the
// crate directory:
//   node tests/libitem_validate_oracle.mjs /path/to/app > src/libitem_validate_oracle.json
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/bimcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const Li = await import(new URL('libitem.js', appDir).href);
const Pv = await import(new URL('packver.js', appDir).href);

const out = {};
const UUID = '11111111-2222-3333-4444-555555555555';
const UUID2 = 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee';
const line = (extra = {}) => ({ type: 'line', layer: '0', color: 7, x1: 0, y1: 0, x2: 10, y2: 10, ...extra });
const circle = (extra = {}) => ({ type: 'circle', layer: '0', color: 0, x: 5, y: 5, r: 3, ...extra });
const textEnt = (extra = {}) => ({ type: 'text', layer: '0', color: '#ff0000', x: 1, y: 2, h: 2, rot: 0, value: 'Sink', ...extra });
const plan = (entities = [line(), circle(), textEnt()], layers = [{ name: '0', color: 7 }]) => ({ layers, entities });
const boxBody = (extra = {}) => ({ type: 'box', x: 0, y: 0, z: 0, w: 10, d: 10, h: 20, ...extra });
const meshBody = (positions = [0, 0, 0, 1, 0, 0, 0, 1, 0], indices = [0, 1, 2]) => ({ type: 'mesh', positions, indices });
const base = (extra = {}) => ({
  format: 'cadcraft-library-item', format_version: 1, uuid: UUID, version: 1, name: 'Hand sink', kind: 'equipment',
  category: 'plumbing/fixtures', ifc: { class: 'IfcFurniture' }, plan: plan(), body: boxBody(),
  params: { width: 10, depth: 10, height: 20, weight_kg: 5, elec: { volts: '120' }, plumb: { cw: '1/2' }, remarks: 'ok' },
  license: { id: 'CC0-1.0', holder: 'ACME', url: 'https://example.org' },
  ...extra,
});
// a record kind (no geometry, no plan entities): material, regulation, component, plant, template, type, kit, data
const blank = (kind, category, extra = {}) => ({
  format: 'cadcraft-library-item', format_version: 1, uuid: UUID, version: 1, name: 'Record', kind, category,
  plan: { layers: [], entities: [] }, body: null, params: {}, license: { id: 'CC0-1.0' }, ...extra,
});
const del = (o, ...keys) => { const c = { ...o }; for (const k of keys) delete c[k]; return c; };
const portOk = (extra = {}) => ({ name: 'in', system: 'cw', direction: 'in', shape: 'round', size: 20, x: 0, y: 0, z: 0, ...extra });

const tag = (i) => 'es-' + String.fromCharCode(65 + Math.floor(i / 26)) + String.fromCharCode(65 + (i % 26));
const record = (label, item, opts = {}) => {
  const partial = !!opts.partial, content = !!opts.content;
  const r = Li.validateItem(item, { partial, content });
  return { label, item, partial, content, out: { ok: r.ok, errors: r.errors } };
};

// ---- validateItem: the shape and the 0.16 kinds ----
const validate = [];
validate.push(record('base equipment, full', base()));
validate.push(record('base equipment, partial', del(base(), 'uuid', 'version', 'license'), { partial: true }));
validate.push(record('base equipment, partial missing plan/body/params', { format: 'cadcraft-library-item', format_version: 1, name: 'X', kind: 'equipment', category: 'plumbing/fixtures' }, { partial: true }));
validate.push(record('non-object: null', null));
validate.push(record('non-object: array', [1, 2]));
validate.push(record('non-object: string', 'item'));
validate.push(record('missing format/format_version', del(base(), 'format', 'format_version')));
validate.push(record('wrong format', base({ format: 'x' })));
validate.push(record('format_version 2', base({ format_version: 2 })));
validate.push(record('bad uuid', base({ uuid: 'nope' })));
validate.push(record('version 0', base({ version: 0 })));
validate.push(record('version 1.5', base({ version: 1.5 })));
validate.push(record('name empty', base({ name: '   ' })));
validate.push(record('name number', base({ name: 5 })));
validate.push(record('long name (501)', base({ name: 'x'.repeat(501) })));
validate.push(record('bad kind', base({ kind: 'lamp' })));
validate.push(record('kind door', base({ kind: 'door', category: 'openings/doors', ifc: { class: 'IfcDoor' } })));
validate.push(record('kind door, wrong class', base({ kind: 'door', category: 'openings/doors', ifc: { class: 'IfcFurniture' } })));
validate.push(record('kind window, wrong class', base({ kind: 'window', category: 'openings/windows', ifc: { class: 'IfcDoor' } })));
validate.push(record('kind window, right class', base({ kind: 'window', category: 'openings/windows', ifc: { class: 'IfcWindow' } })));
validate.push(record('bad category', base({ category: 'no/such' })));
validate.push(record('new 0.16 category', base({ category: 'robotics/arms' })));
validate.push(record('equipment without ifc', del(base(), 'ifc')));
validate.push(record('ifc not an object', base({ ifc: null })));
validate.push(record('ifc bad class', base({ ifc: { class: 'Furniture' } })));
validate.push(record('ifc bad predefined', base({ ifc: { class: 'IfcFurniture', predefined: 'lower' } })));
validate.push(record('ifc extra key', base({ ifc: { class: 'IfcFurniture', x: 1 } })));
validate.push(record('unknown top key', base({ bogus: 1 })));
validate.push(record('old equipment kind still valid (physical)', base({ kind: 'fixture', category: 'plumbing/fixtures' })));
validate.push(record('symbol with IfcAnnotation', base({ kind: 'symbol', category: 'symbols/annotation', ifc: { class: 'IfcAnnotation' } })));

// ---- validateItem: LOD / classification and the content rules ----
validate.push(record('lod 300 + uniclass', base({ lod: 300, classification: [{ system: 'uniclass', code: 'Pr_40_50_30', title: 'Sinks' }] })));
validate.push(record('lod bad value', base({ lod: 250 })));
validate.push(record('lod string', base({ lod: '300' })));
validate.push(record('classification not a list', base({ classification: 'x' })));
validate.push(record('classification 13 codes', base({ classification: Array.from({ length: 13 }, () => ({ system: 'uniclass', code: 'A' })) })));
validate.push(record('classification bad system', base({ classification: [{ system: 'npcs', code: 'A' }] })));
validate.push(record('classification duplicate system', base({ classification: [{ system: 'uniclass', code: 'A' }, { system: 'uniclass', code: 'B' }] })));
validate.push(record('classification bad code', base({ classification: [{ system: 'uniclass', code: 'bad code!' }] })));
validate.push(record('classification long code', base({ classification: [{ system: 'uniclass', code: 'A'.repeat(41) }] })));
validate.push(record('classification title number', base({ classification: [{ system: 'uniclass', code: 'A', title: 5 }] })));
validate.push(record('content on base equipment (no lod, no classification)', base(), { content: true }));
validate.push(record('content ok', base({ lod: 300, classification: [{ system: 'uniclass', code: 'Pr_40_50_30' }] }), { content: true }));
validate.push(record('content: lod present, no classification', base({ lod: 200 }), { content: true }));
validate.push(record('content: annotation needs no classification', base({ kind: 'symbol', category: 'symbols/annotation', ifc: { class: 'IfcAnnotation' } }), { content: true }));
validate.push(record('content: classification present but bad code', base({ lod: 200, classification: [{ system: 'uniclass', code: 'bad code!' }] }), { content: true }));
validate.push(record('content: classification empty array', base({ lod: 200, classification: [] }), { content: true }));
validate.push(record('content: plant needs classification', blank('plant', 'plants/species', { ifc: { class: 'IfcGeographicElement' }, classification: [{ system: 'uniclass', code: 'A' }] }), { content: true }));

// ---- validateItem: plan, body, clearances, params, source_attrs, license ----
validate.push(record('plan unknown type', base({ plan: plan([{ type: 'blob', layer: '0', color: 0 }]) })));
validate.push(record('plan entity unknown key', base({ plan: plan([line({ extra: 1 })]) })));
validate.push(record('plan entity bad color', base({ plan: plan([line({ color: 'red' })]) })));
validate.push(record('plan entity ACI 300', base({ plan: plan([line({ color: 300 })]) })));
validate.push(record('plan entity layer number', base({ plan: plan([line({ layer: 5 })]) })));
validate.push(record('plan hatch not solid', base({ plan: plan([{ type: 'hatch', layer: '0', color: 0, loops: [[0, 0, 10, 0, 10, 10]], solid: false }]) })));
validate.push(record('plan hatch solid', base({ plan: plan([{ type: 'hatch', layer: '0', color: 0, loops: [[0, 0, 10, 0, 10, 10]], solid: true }]) })));
validate.push(record('plan bad loop', base({ plan: plan([{ type: 'hatch', layer: '0', color: 0, loops: [[0, 0, 10]], solid: true }]) })));
validate.push(record('plan poly one point', base({ plan: plan([{ type: 'poly', layer: '0', color: 0, pts: [[0, 0]], closed: true }]) })));
validate.push(record('plan poly three-coordinate point / bulge', base({ plan: plan([{ type: 'poly', layer: '0', color: 0, pts: [[0, 0, 1], [10, 0, 0]], closed: true }]) })));
validate.push(record('plan circle r 0', base({ plan: plan([circle({ r: 0 })]) })));
validate.push(record('plan ellipse ratio 0', base({ plan: plan([{ type: 'ellipse', layer: '0', color: 0, cx: 0, cy: 0, mx: 5, my: 0, ratio: 0, t0: 0, t1: 90 }]) })));
validate.push(record('plan layers not array', base({ plan: { layers: 'x', entities: [] } })));
validate.push(record('plan layer bad color', base({ plan: { layers: [{ name: '0', color: 999 }], entities: [] } })));
validate.push(record('body box negative width', base({ body: boxBody({ w: -1 }) })));
validate.push(record('body mesh ok', base({ body: meshBody() })));
validate.push(record('body mesh bad positions', base({ body: meshBody([1, 2], [0, 1, 2]) })));
validate.push(record('body mesh bad indices', base({ body: { type: 'mesh', positions: [0, 0, 0, 1, 0, 0, 0, 1, 0], indices: [0, 1, 5] } })));
validate.push(record('body mesh index not whole', base({ body: { type: 'mesh', positions: [0, 0, 0, 1, 0, 0, 0, 1, 0], indices: [0, 1, 1.5] } })));
validate.push(record('body unknown type', base({ body: { type: 'sphere' } })));
validate.push(record('body null is fine', base({ body: null })));
validate.push(record('clearances ok', base({ clearances: [{ name: 'front', x: 0, y: -10, z: 0, w: 10, d: 10, h: 20 }] })));
validate.push(record('clearances missing name', base({ clearances: [{ x: 0, y: -10, z: 0, w: 10, d: 10, h: 20 }] })));
validate.push(record('params negative width', base({ params: { width: -1 } })));
validate.push(record('params elec bad key', base({ params: { elec: { steam: 'x' } } })));
validate.push(record('params elec value number', base({ params: { elec: { volts: 120 } } })));
validate.push(record('source_attrs ok', base({ source_attrs: { 'KCL-MFR': 'ACME', ['x'.repeat(256)]: 1 } })));
validate.push(record('license bad id', base({ license: { id: 'WTFPL' } })));
validate.push(record('license PRIVATE ok', base({ license: { id: 'PRIVATE' } })));
validate.push(record('license missing', del(base(), 'license')));

// ---- i18n ----
validate.push(record('i18n ok', base({ i18n: { es: { name: 'Lavabo', description: '', type: '', params: { width: 'Ancho' } }, 'zh-Hant-TW': { name: '水槽' } } })));
validate.push(record('i18n bad tag', base({ i18n: { EN: { name: 'x' } } })));
validate.push(record('i18n bad tag 2', base({ i18n: { 'es-MX-x': { name: 'x' } } })));
validate.push(record('i18n params bad key', base({ i18n: { es: { params: { 'bad key': 'x' } } } })));
validate.push(record('i18n value non-object', base({ i18n: { es: 'x' } })));
validate.push(record('i18n too many languages', base({ i18n: Object.fromEntries(Array.from({ length: 41 }, (_, i) => [tag(i), { name: 'x' }])) })));
validate.push(record('i18n name number', base({ i18n: { es: { name: 5 } } })));
validate.push(record('i18n not an object', base({ i18n: [] })));

// ---- material ----
const materialPack = (extra = {}) => ({ format: 'cc-material', nodes: [{ id: 1 }], links: [], ...extra });
const matItem = (extra = {}) => blank('material', 'materials/brick', {
  material: {
    graph: JSON.stringify(materialPack()),
    maps: { color: { file: 'color.png', sha256: 'a'.repeat(64), media: 'image/png', bytes: 100, convention: 'opengl' } },
    size: [1, 2],
    ...extra,
  },
});
validate.push(record('material ok', matItem()));
validate.push(record('material missing block', blank('material', 'materials/brick')));
validate.push(record('material missing maps', blank('material', 'materials/brick', { material: { graph: JSON.stringify(materialPack()), size: [1, 2] } })));
validate.push(record('material block on equipment', base({ material: matItem().material })));
validate.push(record('material graph missing', blank('material', 'materials/brick', { material: { maps: {}, size: [1, 2] } })));
validate.push(record('material graph not json', matItem({ graph: 'not json' })));
validate.push(record('material graph wrong format', matItem({ graph: JSON.stringify({ format: 'x', nodes: [] }) })));
validate.push(record('material graph too many nodes', matItem({ graph: JSON.stringify({ format: 'cc-material', nodes: Array.from({ length: 257 }, () => ({})) }) })));
validate.push(record('material graph too many links', matItem({ graph: JSON.stringify({ format: 'cc-material', nodes: [], links: Array.from({ length: 1025 }, () => ({})) }) })));
validate.push(record('material maps role bad', blank('material', 'materials/brick', { material: { graph: JSON.stringify(materialPack()), maps: { color: { file: 'a', sha256: 'a'.repeat(64), media: 'image/png', bytes: 1 }, normalx: { file: 'a', sha256: 'a'.repeat(64), media: 'image/png', bytes: 1 } }, size: [1, 2] } })));
validate.push(record('material map sha bad', matItem({ maps: { color: { file: 'a', sha256: 'XYZ', media: 'image/png', bytes: 1 } } })));
validate.push(record('material map media bad', matItem({ maps: { color: { file: 'a', sha256: 'a'.repeat(64), media: 'image/gif', bytes: 1 } } })));
validate.push(record('material map bytes bad', matItem({ maps: { color: { file: 'a', sha256: 'a'.repeat(64), media: 'image/png', bytes: 0 } } })));
validate.push(record('material map convention bad', matItem({ maps: { color: { file: 'a', sha256: 'a'.repeat(64), media: 'image/png', bytes: 1, convention: 'vulkan' } } })));
validate.push(record('material map file missing', matItem({ maps: { color: { sha256: 'a'.repeat(64), media: 'image/png', bytes: 1 } } })));
validate.push(record('material size bad', matItem({ size: [1] })));
validate.push(record('material size zero', matItem({ size: [0, 1] })));
validate.push(record('material with body', matItem({ body: boxBody() })));
validate.push(record('material with plan entities', matItem({ plan: plan() })));
validate.push(record('material with variants', matItem({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 } }] } })));

// ---- regulation ----
const regPack = (extra = {}) => ({ format: 'cadcraft-regulation-pack', version: 1, id: 'ie-2024', rules: [{ id: 'R1' }], ...extra });
const regItem = (extra = {}) => blank('regulation', 'regulations/building', { regulation: regPack(), ...extra });
validate.push(record('regulation ok', regItem()));
validate.push(record('regulation missing block', blank('regulation', 'regulations/building')));
validate.push(record('regulation block on equipment', base({ regulation: regPack() })));
validate.push(record('regulation pack bad format', regItem({ regulation: regPack({ format: 'x' }) })));
validate.push(record('regulation pack version 2', regItem({ regulation: regPack({ version: 2 }) })));
validate.push(record('regulation pack bad id', regItem({ regulation: regPack({ id: 'IE 2024' }) })));
validate.push(record('regulation pack rules not list', regItem({ regulation: regPack({ rules: {} }) })));
validate.push(record('regulation pack 201 rules', regItem({ regulation: regPack({ rules: Array.from({ length: 201 }, () => ({})) }) })));
validate.push(record('regulation too big', regItem({ regulation: regPack({ rules: [{ text: 'x'.repeat(300000) }] }) })));
validate.push(record('regulation with body', regItem({ body: boxBody() })));
validate.push(record('regulation with ports', regItem({ ports: [] })));
validate.push(record('regulation with variants', regItem({ variants: {} })));

// ---- data ----
const dataBlock = (extra = {}) => ({ format: 'my-data', version: 1, text: 'Hello', ...extra });
const dataItem = (extra = {}) => blank('data', 'other/other', { data: dataBlock(), ...extra });
validate.push(record('data ok text', dataItem()));
validate.push(record('data ok value', dataItem({ data: { format: 'my-data', version: 1, value: { a: [1, 2], b: true } } })));
validate.push(record('data missing block', blank('data', 'other/other')));
validate.push(record('data block on equipment', base({ data: dataBlock() })));
validate.push(record('data bad block', dataItem({ data: dataBlock({ format: 'X' }) })));
validate.push(record('data with body', dataItem({ body: boxBody() })));
validate.push(record('data with plan entities', dataItem({ plan: plan() })));
validate.push(record('data with ifc', dataItem({ ifc: { class: 'IfcFurniture' } })));
validate.push(record('data with lod', dataItem({ lod: 300 })));
validate.push(record('data with ports', dataItem({ ports: [] })));
validate.push(record('data with variants', dataItem({ variants: {} })));
validate.push(record('data with classification', dataItem({ classification: [{ system: 'uniclass', code: 'A' }] })));

// ---- component ----
const compRecord = (extra = {}) => ({
  format: 'cadcraft-component', version: 1, id: 'pump-centrifugal', class: 'equipment',
  sources: [{ key: 's1', kind: 'paper', title: 'A paper', url: 'https://example.org/p', date: '2020-01-01', note: 'n' }],
  properties: [{ key: 'head', value: 12, unit: 'm', src: 's1', table: 'T1' }, { key: 'note', value: 'x', src: 's1' }],
  failure_data: [{ mode: 'leak', rate: 0.01, unit: 'per_year', basis: 'b', source: 's1', supplied_by: 'community' }],
  review: { state: 'reviewed', checked_by: 'Jo', note: 'ok' },
  ...extra,
});
const compItem = (extra = {}) => blank('component', 'components/process', { component: compRecord(), ...extra });
validate.push(record('component ok', compItem()));
validate.push(record('component ok without failure_data', compItem({ component: del(compRecord(), 'failure_data') })));
validate.push(record('component ok failure_data null', compItem({ component: compRecord({ failure_data: null }) })));
validate.push(record('component ok unchecked', compItem({ component: compRecord({ review: { state: 'unchecked' } }) })));
validate.push(record('component missing block', blank('component', 'components/process')));
validate.push(record('component block on equipment', base({ component: compRecord() })));
validate.push(record('component not an object', compItem({ component: [] })));
validate.push(record('component unknown key', compItem({ component: compRecord({ extra: 1 }) })));
validate.push(record('component format wrong', compItem({ component: compRecord({ format: 'x' }) })));
validate.push(record('component version 2', compItem({ component: compRecord({ version: 2 }) })));
validate.push(record('component id bad', compItem({ component: compRecord({ id: 'Bad_ID' }) })));
validate.push(record('component class bad', compItem({ component: compRecord({ class: 'thing' }) })));
validate.push(record('component formula number', compItem({ component: compRecord({ formula: 5 }) })));
validate.push(record('component sources not list', compItem({ component: compRecord({ sources: {} }) })));
validate.push(record('component sources 41', compItem({ component: compRecord({ sources: Array.from({ length: 41 }, () => ({ key: 's1', kind: 'paper', title: 'T' })) }) })));
validate.push(record('component source bad key', compItem({ component: compRecord({ sources: [{ key: 'bad key', kind: 'paper', title: 'T' }] }) })));
validate.push(record('component source duplicate key', compItem({ component: compRecord({ sources: [{ key: 's1', kind: 'paper', title: 'T' }, { key: 's1', kind: 'paper', title: 'T' }] }) })));
validate.push(record('component source bad kind', compItem({ component: compRecord({ sources: [{ key: 's1', kind: 'rumour', title: 'T' }] }) })));
validate.push(record('component source title empty', compItem({ component: compRecord({ sources: [{ key: 's1', kind: 'paper', title: '  ' }] }) })));
validate.push(record('component source url http', compItem({ component: compRecord({ sources: [{ key: 's1', kind: 'paper', title: 'T', url: 'http://example.org' }] }) })));
validate.push(record('component source long note', compItem({ component: compRecord({ sources: [{ key: 's1', kind: 'paper', title: 'T', note: 'x'.repeat(501) }] }) })));
validate.push(record('component properties not list', compItem({ component: compRecord({ properties: {} }) })));
validate.push(record('component properties 121', compItem({ component: compRecord({ properties: Array.from({ length: 121 }, () => ({ key: 'k', value: 1, src: 's1' })) }) })));
validate.push(record('component property bad value', compItem({ component: compRecord({ properties: [{ key: 'k', value: true, src: 's1' }] }) })));
validate.push(record('component property missing src', compItem({ component: compRecord({ properties: [{ key: 'k', value: 1, src: 'nope' }] }) })));
validate.push(record('component property unknown key', compItem({ component: compRecord({ properties: [{ key: 'k', value: 1, src: 's1', x: 1 }] }) })));
validate.push(record('component failure_data not list', compItem({ component: compRecord({ failure_data: 'x' }) })));
validate.push(record('component failure_data 201', compItem({ component: compRecord({ failure_data: Array.from({ length: 201 }, () => ({ mode: 'm', rate: 0, unit: 'per_year', source: 's1', supplied_by: 'user' })) }) })));
validate.push(record('component failure bad rate', compItem({ component: compRecord({ failure_data: [{ mode: 'm', rate: -0.1, unit: 'per_year', source: 's1', supplied_by: 'user' }] }) })));
validate.push(record('component failure bad unit', compItem({ component: compRecord({ failure_data: [{ mode: 'm', rate: 0.1, unit: 'per_day', source: 's1', supplied_by: 'user' }] }) })));
validate.push(record('component failure bad supplied_by', compItem({ component: compRecord({ failure_data: [{ mode: 'm', rate: 0.1, unit: 'per_year', source: 's1', supplied_by: 'system' }] }) })));
validate.push(record('component failure missing mode', compItem({ component: compRecord({ failure_data: [{ rate: 0.1, unit: 'per_year', source: 's1', supplied_by: 'user' }] }) })));
validate.push(record('component review bad state', compItem({ component: compRecord({ review: { state: 'published' } }) })));
validate.push(record('component review missing checked_by', compItem({ component: compRecord({ review: { state: 'reviewed' } }) })));
validate.push(record('component review checked_by blank', compItem({ component: compRecord({ review: { state: 'reviewed', checked_by: '  ' } }) })));
validate.push(record('component review unknown key', compItem({ component: compRecord({ review: { state: 'draft', x: 1 } }) })));
validate.push(record('component with body', compItem({ body: boxBody() })));
validate.push(record('component with ports', compItem({ ports: [] })));
validate.push(record('component with variants', compItem({ variants: {} })));

// ---- plant ----
const plantRecord = (extra = {}) => ({
  format: 'cadcraft-plant', version: 1, key: 'quercus-robur', botanical: 'Quercus robur',
  names: { en: 'English oak', 'zh-Hant-TW': '夏櫟' }, type: 'tree', form: 'broadleaf', foliage: 'deciduous',
  size: { mature: { h: 20, s: 15 }, plant: { h: 1, s: 0.5 } }, growth: 'medium', light: ['sun', 'part'],
  water: ['medium'], soil: ['loam', 'clay'], zone: { min: 4, max: 8 }, spacing: 12, container: '', notes: '',
  symbol: 'canopy', model: '', source: '', region: ['temperate'], ...extra,
});
const plantItem = (extra = {}) => blank('plant', 'plants/species', { ifc: { class: 'IfcGeographicElement' }, plant: plantRecord(), ...extra });
validate.push(record('plant ok', plantItem()));
validate.push(record('plant ok without zone and spacing', plantItem({ plant: del(plantRecord(), 'zone', 'spacing') })));
validate.push(record('plant missing block', blank('plant', 'plants/species', { ifc: { class: 'IfcGeographicElement' } })));
validate.push(record('plant unmatched plant_extra', plantItem({ ports: [] })));
validate.push(record('plant with body', plantItem({ body: boxBody() })));
validate.push(record('plant unknown key', plantItem({ plant: plantRecord({ extra: 1 }) })));
validate.push(record('plant format wrong', plantItem({ plant: plantRecord({ format: 'x' }) })));
validate.push(record('plant key bad', plantItem({ plant: plantRecord({ key: 'Quercus_Robur' }) })));
validate.push(record('plant botanical empty', plantItem({ plant: plantRecord({ botanical: ' ' }) })));
validate.push(record('plant names bad tag', plantItem({ plant: plantRecord({ names: { english: 'Oak' } }) })));
validate.push(record('plant names value number', plantItem({ plant: plantRecord({ names: { en: 5 } }) })));
validate.push(record('plant names 41', plantItem({ plant: plantRecord({ names: Object.fromEntries(Array.from({ length: 41 }, (_, i) => [tag(i), 'x'])) }) })));
validate.push(record('plant type bad', plantItem({ plant: plantRecord({ type: 'bush' }) })));
validate.push(record('plant form bad', plantItem({ plant: plantRecord({ form: 'round' }) })));
validate.push(record('plant light not list', plantItem({ plant: plantRecord({ light: 'sun' }) })));
validate.push(record('plant light bad value', plantItem({ plant: plantRecord({ light: ['sun', 'moon'] }) })));
validate.push(record('plant soil bad value', plantItem({ plant: plantRecord({ soil: ['lava'] }) })));
validate.push(record('plant region bad value', plantItem({ plant: plantRecord({ region: ['arctic'] }) })));
validate.push(record('plant size missing', plantItem({ plant: del(plantRecord(), 'size') })));
validate.push(record('plant mature height 151', plantItem({ plant: plantRecord({ size: { mature: { h: 151, s: 15 } } }) })));
validate.push(record('plant mature missing s', plantItem({ plant: plantRecord({ size: { mature: { h: 20 } } }) })));
validate.push(record('plant plant size bad', plantItem({ plant: plantRecord({ size: { mature: { h: 20, s: 15 }, plant: 'x' } }) })));
validate.push(record('plant size unknown key', plantItem({ plant: plantRecord({ size: { mature: { h: 20, s: 15 }, extra: 1 } }) })));
validate.push(record('plant zone min > max', plantItem({ plant: plantRecord({ zone: { min: 9, max: 8 } }) })));
validate.push(record('plant zone not whole', plantItem({ plant: plantRecord({ zone: { min: 4.5, max: 8 } }) })));
validate.push(record('plant zone max 14', plantItem({ plant: plantRecord({ zone: { min: 4, max: 14 } }) })));
validate.push(record('plant zone 0', plantItem({ plant: plantRecord({ zone: { min: 0, max: 8 } }) })));
validate.push(record('plant spacing 51', plantItem({ plant: plantRecord({ spacing: 51 }) })));
validate.push(record('plant spacing negative', plantItem({ plant: plantRecord({ spacing: -1 }) })));
validate.push(record('plant symbol bad', plantItem({ plant: plantRecord({ symbol: 'star' }) })));
validate.push(record('plant symbol empty ok', plantItem({ plant: plantRecord({ symbol: '' }) })));
validate.push(record('plant notes number', plantItem({ plant: plantRecord({ notes: 5 }) })));

// ---- template ----
const tplRecord = (extra = {}) => ({
  format: 'cadcraft-doc-template', version: 1, key: 'electrical-spec', trade: 'electrical', title: 'Electrical specification',
  text: 'Conductor size: {size}', tags: [{ name: 'Size', kind: 'length', values: [1, 2, '3'], classes: ['IfcCableSegment'], note: 'mm²' }],
  ...extra,
});
const tplItem = (extra = {}) => blank('template', 'templates/specification', { template: tplRecord(), ...extra });
validate.push(record('template ok', tplItem()));
validate.push(record('template missing block', blank('template', 'templates/specification')));
validate.push(record('template block on equipment', base({ template: tplRecord() })));
validate.push(record('template not an object', tplItem({ template: [] })));
validate.push(record('template unknown key', tplItem({ template: tplRecord({ extra: 1 }) })));
validate.push(record('template format wrong', tplItem({ template: tplRecord({ format: 'x' }) })));
validate.push(record('template key bad', tplItem({ template: tplRecord({ key: 'Electrical_Spec' }) })));
validate.push(record('template trade empty', tplItem({ template: tplRecord({ trade: ' ' }) })));
validate.push(record('template title long', tplItem({ template: tplRecord({ title: 'x'.repeat(121) }) })));
validate.push(record('template text empty', tplItem({ template: tplRecord({ text: '   ' }) })));
validate.push(record('template text markup', tplItem({ template: tplRecord({ text: '<script>alert(1)</script>' }) })));
validate.push(record('template text markup uppercase', tplItem({ template: tplRecord({ text: '<  IFrame src=x>' }) })));
validate.push(record('template text with <div> ok', tplItem({ template: tplRecord({ text: '<div>{size}</div>' }) })));
validate.push(record('template tags not list', tplItem({ template: tplRecord({ tags: {} }) })));
validate.push(record('template tags 41', tplItem({ template: tplRecord({ tags: Array.from({ length: 41 }, () => ({ name: 'T', kind: 'text' })) }) })));
validate.push(record('template tag not an object', tplItem({ template: tplRecord({ tags: [5] }) })));
validate.push(record('template tag unknown key', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', extra: 1 }] }) })));
validate.push(record('template tag name empty', tplItem({ template: tplRecord({ tags: [{ name: '', kind: 'text' }] }) })));
validate.push(record('template tag name long', tplItem({ template: tplRecord({ tags: [{ name: 'x'.repeat(81), kind: 'text' }] }) })));
validate.push(record('template tag kind bad', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'float' }] }) })));
validate.push(record('template tag values not list', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', values: 'x' }] }) })));
validate.push(record('template tag values 61', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', values: Array.from({ length: 61 }, (_, i) => i) }] }) })));
validate.push(record('template tag values bad entry', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', values: ['x', null] }] }) })));
validate.push(record('template tag values long', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', values: ['x'.repeat(81)] }] }) })));
validate.push(record('template tag values long number', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', values: [1e30] }] }) })));
validate.push(record('template tag classes ok', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', classes: ['A'] }] }) })));
validate.push(record('template tag note number', tplItem({ template: tplRecord({ tags: [{ name: 'T', kind: 'text', note: 5 }] }) })));
validate.push(record('template with body', tplItem({ body: boxBody() })));
validate.push(record('template with variants', tplItem({ variants: {} })));

// ---- type (BK.21) and barriers ----
const typePack = (extra = {}) => ({
  format: 'cadcraft-type-pack', version: 1,
  types: [{ kind: 'wall', recipe: { layers: [{ t: 60 }, { t: 40 }] } }], materials: [], ...extra,
});
const wallType = (extra = {}) => ({
  format: 'cadcraft-library-item', format_version: 1, uuid: UUID, version: 1, name: 'Wall 100', kind: 'type',
  category: 'types/walls', ifc: { class: 'IfcWallType' },
  type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack() },
  plan: { layers: [], entities: [] }, body: null, params: {}, license: { id: 'CC0-1.0' }, ...extra,
});
validate.push(record('type wall ok', wallType()));
validate.push(record('type wall content ok', wallType(), { content: true }));
validate.push(record('type wall content missing lod', wallType({ type: { element: 'wall', thickness: 100, layers: 2, pack: typePack() } }), { content: true }));
validate.push(record('type with item lod only, content', wallType({ type: { element: 'wall', thickness: 100, layers: 2, pack: typePack() }, lod: 300 }), { content: true }));
validate.push(record('type missing block', blank('type', 'types/walls', { ifc: { class: 'IfcWallType' } })));
validate.push(record('type block on equipment', base({ type: { element: 'wall', thickness: 100, layers: 2, pack: typePack() } })));
validate.push(record('type element bad', wallType({ type: { element: 'column', thickness: 100, layers: 2, pack: typePack() } })));
validate.push(record('type lod bad', wallType({ type: { element: 'wall', lod: 250, thickness: 100, layers: 2, pack: typePack() } })));
validate.push(record('type lod differs from item lod', wallType({ lod: 300, type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack() } })));
validate.push(record('type thickness missing', wallType({ type: { element: 'wall', lod: 200, layers: 2, pack: typePack() } })));
validate.push(record('type thickness 0', wallType({ type: { element: 'wall', lod: 200, thickness: 0, layers: 2, pack: typePack() } })));
validate.push(record('type layers missing', wallType({ type: { element: 'wall', lod: 200, thickness: 100, pack: typePack() } })));
validate.push(record('type layers 0', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 0, pack: typePack() } })));
validate.push(record('type layers not whole', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 1.5, pack: typePack() } })));
validate.push(record('type pack missing', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2 } })));
validate.push(record('type pack not an object', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: [] } })));
validate.push(record('type pack format wrong', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ format: 'x' }) } })));
validate.push(record('type pack version 2', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ version: 2 }) } })));
validate.push(record('type pack two types', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ types: [{ kind: 'wall', recipe: { layers: [{ t: 100 }] } }, { kind: 'wall' }] }) } })));
validate.push(record('type pack materials not list', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ materials: {} }) } })));
validate.push(record('type pack type not object', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ types: ['x'] }) } })));
validate.push(record('type pack kind differs', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ types: [{ kind: 'floor', recipe: { layers: [{ t: 60 }, { t: 40 }] } }] }) } })));
validate.push(record('type pack layers count differs', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 3, pack: typePack({ types: [{ kind: 'wall', recipe: { layers: [{ t: 60 }, { t: 40 }] } }] }) } })));
validate.push(record('type pack thickness sum differs', wallType({ type: { element: 'wall', lod: 200, thickness: 90, layers: 2, pack: typePack() } })));
validate.push(record('type pack thickness sum rounds', wallType({ type: { element: 'wall', lod: 200, thickness: 100.02, layers: 2, pack: typePack({ types: [{ kind: 'wall', recipe: { layers: [{ t: 60 }, { t: 40 }] } }] }) } })));
validate.push(record('type pack no recipe layers', wallType({ type: { element: 'wall', lod: 200, thickness: 100, layers: 2, pack: typePack({ types: [{ kind: 'wall' }] }) } })));
validate.push(record('type ifc class wrong', wallType({ ifc: { class: 'IfcFurniture' } })));
validate.push(record('type without ifc', del(wallType(), 'ifc')));
validate.push(record('type with body', wallType({ body: boxBody() })));
validate.push(record('type with ports', wallType({ ports: [] })));
validate.push(record('type with variants', wallType({ variants: {} })));
validate.push(record('type category types/barriers on wall', wallType({ category: 'types/barriers' })));
validate.push(record('type ifc Railing on wall', wallType({ ifc: { class: 'IfcRailingType' } })));

const barrierType = (barrier, extra = {}) => wallType({
  category: 'types/barriers', ifc: { class: 'IfcRailingType', predefined: 'GUARDRAIL' },
  type: { element: 'barrier', ...barrier }, ...extra,
});
const guard = { barrier: { subtype: 'guard', height: 1100, infill: 'panel', postSize: 40, postSpacing: 1500, railSize: 40, infillSize: 20, infillGap: 100 } };
validate.push(record('barrier guard ok', barrierType(guard)));
validate.push(record('barrier fence ok', barrierType({ barrier: { subtype: 'fence', height: 1800, style: 'panel', terrain: 'raked', postSize: 40, postSpacing: 2400, rails: 3, railSize: 40, picketW: 20, picketGap: 30, panelThk: 20, gap: 10, maxGap: 100, embed: 600 } }, { ifc: { class: 'IfcRailingType', predefined: 'FENCE' } })));
validate.push(record('barrier handrail ok', barrierType({ barrier: { subtype: 'handrail', height: 900, profile: 'round', railSize: 40, wallGap: 50, bracketSpacing: 1200 } }, { ifc: { class: 'IfcRailingType', predefined: 'HANDRAIL' } })));
validate.push(record('barrier guardrail ok', barrierType({ barrier: { subtype: 'guardrail', height: 750, beam: 'w-beam', postSize: 100, postSpacing: 2000, beamDepth: 200 } }, { ifc: { class: 'IfcRailingType', predefined: 'GUARDRAIL' } })));
validate.push(record('barrier missing barrier', barrierType({})));
validate.push(record('barrier subtype missing', barrierType({ barrier: { height: 1100 } })));
validate.push(record('barrier subtype unknown', barrierType({ barrier: { subtype: 'wall', height: 1100 } })));
validate.push(record('barrier missing height', barrierType({ barrier: { subtype: 'guard', infill: 'panel' } })));
validate.push(record('barrier height 0', barrierType({ barrier: { subtype: 'guard', height: 0 } })));
validate.push(record('barrier height string', barrierType({ barrier: { subtype: 'guard', height: '1100' } })));
validate.push(record('barrier bad infill', barrierType({ barrier: { subtype: 'guard', height: 1100, infill: 'glass' } })));
validate.push(record('barrier bad postSize', barrierType({ barrier: { subtype: 'guard', height: 1100, postSize: -1 } })));
validate.push(record('barrier bad rails int', barrierType({ barrier: { subtype: 'fence', height: 1800, rails: 2.5 } })));
validate.push(record('barrier rails 9', barrierType({ barrier: { subtype: 'fence', height: 1800, rails: 9 } })));
validate.push(record('barrier wrong predefined', barrierType(guard, { ifc: { class: 'IfcRailingType', predefined: 'HANDRAIL' } })));
validate.push(record('barrier no predefined', barrierType(guard, { ifc: { class: 'IfcRailingType' } })));
validate.push(record('barrier wrong category', barrierType(guard, { category: 'types/walls' })));
validate.push(record('barrier wrong ifc class', barrierType(guard, { ifc: { class: 'IfcWallType', predefined: 'GUARDRAIL' } })));
validate.push(record('barrier with layers', barrierType({ layers: 2 })));
validate.push(record('barrier unknown field', barrierType({ barrier: { subtype: 'guard', height: 1100, style: 'panel' } })));

// ---- dynamic (PB.1) ----
const dynItem = (dynamic, extra = {}) => base({ dynamic, ...extra });
const dynBase = (extra = {}) => ({ format: 'cadcraft-parametric-block', version: 1, params: [{ key: 'w', label: 'Width', value: 10 }], ...extra });
validate.push(record('dynamic ok', dynItem(dynBase({ text: [{ key: 2, x: 1, y: 2, ha: 'center', va: 'middle', wf: 1, ls: 1.5, ww: 100, text: 'Sink\nTwo' }] }))));
validate.push(record('dynamic ok with grid lists', dynItem(dynBase({ vis: [{ objects: [0, 1] }], acts: [{ key: 2, keys: [0, 1] }], grips: [{ key: 0 }], tables: [{}], text: [{ key: 2, x: 0, y: 0 }] }))));
validate.push(record('dynamic ok more', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, more: [3] }] }), { plan: plan([line(), circle(), textEnt(), textEnt({ value: 'Line 2' })]) })));
validate.push(record('dynamic on material', blank('material', 'materials/brick', { material: { graph: JSON.stringify(materialPack()), maps: {}, size: [1, 2] }, dynamic: dynBase() })));
validate.push(record('dynamic format wrong', dynItem(dynBase({ format: 'x' }))));
validate.push(record('dynamic version 2', dynItem(dynBase({ version: 2 }))));
validate.push(record('dynamic params missing', dynItem(del(dynBase(), 'params'))));
validate.push(record('dynamic params empty', dynItem(dynBase({ params: [] }))));
validate.push(record('dynamic params not list', dynItem(dynBase({ params: 'x' }))));
validate.push(record('dynamic params entry not object', dynItem(dynBase({ params: [1] }))));
validate.push(record('dynamic vis 21', dynItem(dynBase({ vis: Array.from({ length: 21 }, () => ({})) }))));
validate.push(record('dynamic acts 401', dynItem(dynBase({ acts: Array.from({ length: 401 }, () => ({})) }))));
validate.push(record('dynamic unknown key', dynItem(dynBase({ extra: 1 }))));
validate.push(record('dynamic act key out of range', dynItem(dynBase({ acts: [{ key: 3 }] }))));
validate.push(record('dynamic act key negative', dynItem(dynBase({ acts: [{ key: -1 }] }))));
validate.push(record('dynamic act key not whole', dynItem(dynBase({ acts: [{ key: 0.5 }] }))));
validate.push(record('dynamic act keys not list', dynItem(dynBase({ acts: [{ keys: 'x' }] }))));
validate.push(record('dynamic vis objects bad', dynItem(dynBase({ vis: [{ objects: [0, 9] }] }))));
validate.push(record('dynamic text not list', dynItem(dynBase({ text: {} }))));
validate.push(record('dynamic text entry not object', dynItem(dynBase({ text: [5] }))));
validate.push(record('dynamic text key not text entity', dynItem(dynBase({ text: [{ key: 0, x: 0, y: 0 }] }))));
validate.push(record('dynamic text key missing', dynItem(dynBase({ text: [{ x: 0, y: 0 }] }))));
validate.push(record('dynamic text key duplicate', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0 }, { key: 2, x: 1, y: 1 }] }))));
validate.push(record('dynamic text control char', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, text: 'a\u0001b' }] }))));
validate.push(record('dynamic text too long', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, text: 'x'.repeat(4001) }] }))));
validate.push(record('dynamic text ww bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, ww: 0 }] }))));
validate.push(record('dynamic text ls bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, ls: 0.2 }] }))));
validate.push(record('dynamic text x bad', dynItem(dynBase({ text: [{ key: 2, x: 1e8, y: 0 }] }))));
validate.push(record('dynamic text x missing', dynItem(dynBase({ text: [{ key: 2, y: 0 }] }))));
validate.push(record('dynamic text ha bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, ha: 'justify' }] }))));
validate.push(record('dynamic text va bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, va: 'center' }] }))));
validate.push(record('dynamic text wf bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, wf: 0 }] }))));
validate.push(record('dynamic text more bad', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, more: [2] }] }))));
validate.push(record('dynamic text more not array', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, more: 3 }] }))));
validate.push(record('dynamic text more 501', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, more: Array.from({ length: 501 }, () => 2) }] }))));
validate.push(record('dynamic text more to line', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, more: [0] }] }))));
validate.push(record('dynamic text unknown key', dynItem(dynBase({ text: [{ key: 2, x: 0, y: 0, zz: 1 }] }))));

// ---- kit (BK.98) with packver ----
const templateKit = (kit = {}, extra = {}) => blank('kit', 'kits/templates', {
  kit: { type: 'project-template', app: 'cadcraft', summary: 'A template', file: { format: 'ifc-step', data: '  ISO-10303-21;\nHEADER;' }, version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['first'] }], ...kit },
  ...extra,
});
const withKit = (it, f) => { const c = JSON.parse(JSON.stringify(it)); f(c.kit); return c; };
const quickKit = (kit = {}, extra = {}) => blank('kit', 'kits/quick', {
  kit: { type: 'quick-kit', app: 'bimcraft', apps: ['cadcraft', 'bimcraft'], summary: 'A kit', members: [{ uuid: UUID2, name: 'Hand sink' }], version: '0.2.0', changelog: [{ version: '0.2.0', date: '2026-12-20', changed: ['one'] }], ...kit },
  ...extra,
});
validate.push(record('kit project-template ok', templateKit()));
validate.push(record('kit quick-kit ok', quickKit()));
validate.push(record('kit missing block', blank('kit', 'kits/templates')));
validate.push(record('kit block on equipment', base({ kit: { type: 'project-template' } })));
validate.push(record('kit type bad', templateKit({ type: 'collection' })));
validate.push(record('kit app bad', templateKit({ app: 'CadCraft' })));
validate.push(record('kit apps not list', quickKit({ apps: 'bimcraft' })));
validate.push(record('kit apps 9', quickKit({ apps: Array.from({ length: 9 }, () => 'bimcraft') })));
validate.push(record('kit apps bad name', quickKit({ apps: ['BimCraft'] })));
validate.push(record('kit summary number', quickKit({ summary: 5 })));
validate.push(record('kit project-template app missing', withKit(templateKit(), (k) => delete k.app)));
validate.push(record('kit project-template file missing', withKit(templateKit(), (k) => delete k.file)));
validate.push(record('kit project-template file format bad', templateKit({ file: { format: 'ifc-xml', data: 'ISO-10303-21;' } })));
validate.push(record('kit project-template file data bad', templateKit({ file: { format: 'ifc-step', data: 'not ifc' } })));
validate.push(record('kit project-template members present', templateKit({ members: [{ uuid: UUID2 }] })));
validate.push(record('kit quick-kit file present', quickKit({ file: { format: 'ifc-step', data: 'ISO-10303-21;' } })));
validate.push(record('kit quick-kit members missing', withKit(quickKit(), (k) => delete k.members)));
validate.push(record('kit quick-kit members empty', quickKit({ members: [] })));
validate.push(record('kit quick-kit members 201', quickKit({ members: Array.from({ length: 201 }, () => ({ uuid: UUID2 })) })));
validate.push(record('kit quick-kit member not object', quickKit({ members: [5] })));
validate.push(record('kit quick-kit member uuid bad', quickKit({ members: [{ uuid: 'nope' }] })));
validate.push(record('kit quick-kit member unknown key', quickKit({ members: [{ uuid: UUID2, extra: 1 }] })));
validate.push(record('kit quick-kit member name number', quickKit({ members: [{ uuid: UUID2, name: 5 }] })));
validate.push(record('kit version bad', templateKit({ version: '1.0' })));
validate.push(record('kit version 1.0.0 without adopted', templateKit({ version: '1.0.0', changelog: [{ version: '1.0.0', date: '2026-12-20', added: ['first'] }] })));
validate.push(record('kit version 1.0.0 adopted ok', templateKit({ version: '1.0.0', adopted: { by: 'owner', date: '2026-12-20' }, changelog: [{ version: '1.0.0', date: '2026-12-20', added: ['first'] }] })));
validate.push(record('kit adopted on 0.x', templateKit({ adopted: { by: 'owner', date: '2026-12-20' } })));
validate.push(record('kit adopted bad date', templateKit({ adopted: { by: 'owner', date: '2026-02-30' }, version: '0.1.0' })));
validate.push(record('kit changelog missing', withKit(templateKit(), (k) => delete k.changelog)));
validate.push(record('kit changelog empty', templateKit({ changelog: [] })));
validate.push(record('kit changelog order wrong', templateKit({ changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['x'] }, { version: '0.2.0', date: '2026-12-21', added: ['y'] }], version: '0.2.0' })));
validate.push(record('kit with body', templateKit({}, { body: boxBody() })));
validate.push(record('kit with ports', quickKit({}, { ports: [] })));

// ---- ports ----
const portRect = { name: 'out', system: 'san', direction: 'out', shape: 'rect', size: 10, h: 5, x: 1, y: 2, z: 3, axis: [1, 0, 0], nominal: '2' };
validate.push(record('ports ok', base({ ports: [portOk(), portRect] })));
validate.push(record('ports not list', base({ ports: {} })));
validate.push(record('ports duplicate names', base({ ports: [portOk(), portOk({ system: 'hw' })] })));
validate.push(record('ports missing fields', base({ ports: [{ name: 'a', x: 0, y: 0, z: 0 }] })));
validate.push(record('ports empty name', base({ ports: [portOk({ name: ' ' })] })));
validate.push(record('ports bad system', base({ ports: [portOk({ system: 'steam' })] })));
validate.push(record('ports bad direction', base({ ports: [portOk({ direction: 'sideways' })] })));
validate.push(record('ports bad shape', base({ ports: [portOk({ shape: 'square' })] })));
validate.push(record('ports size 0', base({ ports: [portOk({ size: 0 })] })));
validate.push(record('ports rect missing h', base({ ports: [del(portRect, 'h')] })));
validate.push(record('ports oval missing h', base({ ports: [del(portOk({ shape: 'oval' }), 'h')] })));
validate.push(record('ports x missing', base({ ports: [del(portOk(), 'x')] })));
validate.push(record('ports x string', base({ ports: [portOk({ x: '1' })] })));
validate.push(record('ports nominal too long', base({ ports: [portOk({ nominal: 'x'.repeat(21) })] })));
validate.push(record('ports nominal not text', base({ ports: [portOk({ nominal: 2 })] })));
validate.push(record('ports axis bad', base({ ports: [portOk({ axis: [0, 0, 'x'] })] })));
validate.push(record('ports axis zero', base({ ports: [portOk({ axis: [0, 0, 0] })] })));
validate.push(record('ports axis two coords', base({ ports: [portOk({ axis: [1, 0] })] })));
validate.push(record('ports 33 entries', base({ ports: Array.from({ length: 33 }, (_, i) => portOk({ name: 'p' + i })) })));
validate.push(record('ports entry not object', base({ ports: [5] })));

// ---- variants ----
const variantOk = {
  columns: [{ key: 'width', label: 'Width', unit: 'mm' }, { key: 'depth', label: 'Depth', unit: 'mm' }],
  rows: [
    { id: 'w60', name: '600 wide', values: { width: 60, depth: 50 }, body: boxBody({ w: 60 }), footprint: { x: 0, y: 0, w: 60, d: 50 }, ports: [portOk()] },
    { id: 'w90', name: '900 wide', values: { width: '900', depth: 50 } },
  ],
  default: 'w60',
};
validate.push(record('variants ok', base({ variants: variantOk })));
validate.push(record('variants not an object', base({ variants: [] })));
validate.push(record('variants unknown key', base({ variants: { ...variantOk, extra: 1 } })));
validate.push(record('variants columns missing', base({ variants: del(variantOk, 'columns') })));
validate.push(record('variants columns not list', base({ variants: { ...variantOk, columns: 'x' } })));
validate.push(record('variants columns empty', base({ variants: { ...variantOk, columns: [] } })));
validate.push(record('variants columns 25', base({ variants: { ...variantOk, columns: Array.from({ length: 25 }, (_, i) => ({ key: 'c' + i })), rows: [{ id: 'r', name: 'R', values: {} }] } })));
validate.push(record('variants column not object', base({ variants: { ...variantOk, columns: [5] } })));
validate.push(record('variants column key missing', base({ variants: { ...variantOk, columns: [{ label: 'x' }] } })));
validate.push(record('variants column key bad', base({ variants: { ...variantOk, columns: [{ key: 'bad key' }] } })));
validate.push(record('variants column duplicate', base({ variants: { ...variantOk, columns: [{ key: 'a' }, { key: 'a' }] } })));
validate.push(record('variants column label number', base({ variants: { ...variantOk, columns: [{ key: 'a', label: 5 }] } })));
validate.push(record('variants rows missing', base({ variants: del(variantOk, 'rows') })));
validate.push(record('variants rows not list', base({ variants: { ...variantOk, rows: 'x' } })));
validate.push(record('variants rows empty', base({ variants: { ...variantOk, rows: [] } })));
validate.push(record('variants row not object', base({ variants: { ...variantOk, rows: [5] } })));
validate.push(record('variants row id missing', base({ variants: { columns: [{ key: 'a' }], rows: [{ name: 'R', values: { a: 1 } }] } })));
validate.push(record('variants row id bad', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'bad id', name: 'R', values: { a: 1 } }] } })));
validate.push(record('variants row id duplicate', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 } }, { id: 'r', name: 'S', values: { a: 2 } }] } })));
validate.push(record('variants row name missing', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', values: { a: 1 } }] } })));
validate.push(record('variants row name empty', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: ' ', values: { a: 1 } }] } })));
validate.push(record('variants row values missing', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R' }] } })));
validate.push(record('variants row values not object', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: 'x' }] } })));
validate.push(record('variants row value extra cell', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1, b: 2 } }] } })));
validate.push(record('variants row value missing cell', base({ variants: { columns: [{ key: 'a' }, { key: 'b' }], rows: [{ id: 'r', name: 'R', values: { a: 1 } }] } })));
validate.push(record('variants row value bad', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: true } }] } })));
validate.push(record('variants row value long text', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 'x'.repeat(501) } }] } })));
validate.push(record('variants row body bad', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 }, body: { type: 'box', x: 0, y: 0, z: 0, w: 0, d: 1, h: 1 } }] } })));
validate.push(record('variants row footprint missing d', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 }, footprint: { x: 0, y: 0, w: 1 } }] } })));
validate.push(record('variants row footprint unknown key', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 }, footprint: { x: 0, y: 0, w: 1, d: 1, z: 0 } }] } })));
validate.push(record('variants row ports bad', base({ variants: { columns: [{ key: 'a' }], rows: [{ id: 'r', name: 'R', values: { a: 1 }, ports: [{ name: 'p' }] }] } })));
validate.push(record('variants default unknown', base({ variants: { ...variantOk, default: 'nope' } })));
validate.push(record('variants default number', base({ variants: { ...variantOk, default: 5 } })));
validate.push(record('variants default null', base({ variants: { ...variantOk, default: null } })));

// ---- connectors ----
validate.push(record('connectors ok', base({ connectors: [{ name: 'c1', type: 'point' }] })));
validate.push(record('connectors not list', base({ connectors: {} })));
validate.push(record('connectors 25', base({ connectors: Array.from({ length: 25 }, () => ({})) })));
validate.push(record('connectors entry not object', base({ connectors: [5] })));
validate.push(record('connectors entry array', base({ connectors: [[]] })));

// ---- provenance ----
validate.push(record('provenance ok', base({ provenance: { library: 'librarycraft', item: UUID, version: 2, sha256: 'a'.repeat(64), source_file: 'x.json', source_sha256: 'b'.repeat(64), published_at: '2026-12-20', } })));
validate.push(record('provenance nulls ok', base({ provenance: { library: null, item: null, version: null } })));
validate.push(record('provenance version 0', base({ provenance: { version: 0 } })));
validate.push(record('provenance unknown key', base({ provenance: { x: 1 } })));

// ---- 50-error cap ----
validate.push(record('error cap at 50', base(Object.fromEntries(Array.from({ length: 60 }, (_, i) => ['zz' + i, i])))));

// ---- checkDataBlock ----
const dataBlocks = [];
const db = (label, input) => dataBlocks.push({ label, input, out: Li.checkDataBlock(input) });
db('not an object: null', null);
db('not an object: array', []);
db('not an object: string', 'x');
db('not an object: number', 5);
db('ok text', { format: 'my-data', version: 1, text: 'Hello' });
db('ok text empty', { format: 'my-data', version: 1, text: '' });
db('ok value object', { format: 'my-data', version: 2, value: { a: [1, 2, 3], b: true, c: null, d: 'x' } });
db('ok value array', { format: 'my-data', version: 1, value: [1, 'a', null] });
db('ok addon empty', { format: 'my-data', version: 1, addon: '', text: 'x' });
db('ok addon id', { format: 'my-data', version: 1, addon: 'my-addon', text: 'x' });
db('ok source', { format: 'my-data', version: 1, text: 'x', source: { title: 'T', edition: '1', note: 'n' } });
db('unknown key', { format: 'my-data', version: 1, text: 'x', extra: 1 });
db('unknown keys several', { format: 'my-data', version: 1, text: 'x', b: 1, a: 2, 2: 3, 1: 4 });
db('bad format short', { format: 'ab', version: 1, text: 'x' });
db('bad format upper', { format: 'My-data', version: 1, text: 'x' });
db('bad format number', { format: 5, version: 1, text: 'x' });
db('bad format missing', { version: 1, text: 'x' });
db('bad version 0', { format: 'my-data', version: 0, text: 'x' });
db('bad version 1.5', { format: 'my-data', version: 1.5, text: 'x' });
db('bad version 2147483648', { format: 'my-data', version: 2147483648, text: 'x' });
db('bad version string', { format: 'my-data', version: '1', text: 'x' });
db('bad addon', { format: 'my-data', version: 1, addon: 'X', text: 'x' });
db('bad addon short', { format: 'my-data', version: 1, addon: 'ab', text: 'x' });
db('bad addon number', { format: 'my-data', version: 1, addon: 5, text: 'x' });
db('source not object', { format: 'my-data', version: 1, text: 'x', source: 'x' });
db('source null', { format: 'my-data', version: 1, text: 'x', source: null });
db('source unknown key', { format: 'my-data', version: 1, text: 'x', source: { author: 'A' } });
db('source field number', { format: 'my-data', version: 1, text: 'x', source: { title: 5 } });
db('source title 301', { format: 'my-data', version: 1, text: 'x', source: { title: 'x'.repeat(301) } });
db('source edition 201', { format: 'my-data', version: 1, text: 'x', source: { edition: 'x'.repeat(201) } });
db('source note 401', { format: 'my-data', version: 1, text: 'x', source: { note: 'x'.repeat(401) } });
db('both text and value', { format: 'my-data', version: 1, text: 'x', value: {} });
db('neither text nor value', { format: 'my-data', version: 1 });
db('text number', { format: 'my-data', version: 1, text: 5 });
db('value null', { format: 'my-data', version: 1, value: null });
db('value string', { format: 'my-data', version: 1, value: 'x' });
db('value number', { format: 'my-data', version: 1, value: 5 });
db('value false', { format: 'my-data', version: 1, value: false });
db('value nested 12 ok', { format: 'my-data', version: 1, value: (() => { let v = { a: 1 }; for (let i = 0; i < 12; i++) v = { a: v }; return v; })() });
db('value nested 13 too deep', { format: 'my-data', version: 1, value: (() => { let v = { a: 1 }; for (let i = 0; i < 13; i++) v = { a: v }; return v; })() });
db('value array nested 13 too deep', { format: 'my-data', version: 1, value: (() => { let v = [1]; for (let i = 0; i < 13; i++) v = [v]; return v; })() });
db('value whole number too big', { format: 'my-data', version: 1, value: { n: 9007199254740994 } });
db('value whole number at 2^53 ok', { format: 'my-data', version: 1, value: { n: 9007199254740992 } });
db('value float ok', { format: 'my-data', version: 1, value: { n: 1.5 } });
db('value nested bad (array)', { format: 'my-data', version: 1, value: { a: [1, { b: 9007199254740994 }] } });
db('value string nested too deep', { format: 'my-data', version: 1, value: (() => { let v = { a: 1 }; for (let i = 0; i < 13; i++) v = { a: v }; return v; })() });
db('many errors order', { format: 'BAD', version: 0, addon: 'X', source: { title: 5, author: 'a' }, text: 5 });

// ---- packver ----
const packver = [];
const pv = (label, doc, path) => {
  const r = Pv.validatePackVersion(doc, path);
  packver.push({ label, doc, path: path ?? 'pack', out: { ok: r.ok, errors: r.errors } });
};
const logOk = [{ version: '0.1.0', date: '2026-12-20', added: ['first'] }];
pv('null', null);
pv('array', []);
pv('string', 'x');
pv('empty object', {});
pv('ok 0.1.0', { version: '0.1.0', changelog: logOk });
pv('ok custom path', { version: '0.1.0', changelog: logOk }, 'kit');
pv('version length 7', { version: '1.2.3456789', changelog: logOk });
pv('version 01.2.3', { version: '01.2.3', changelog: logOk });
pv('version v0.1.0', { version: 'v0.1.0', changelog: logOk });
pv('version 1.2', { version: '1.2', changelog: logOk });
pv('version 1.2.3.4', { version: '1.2.3.4', changelog: logOk });
pv('version number', { version: 1, changelog: logOk });
pv('version negative', { version: '-1.0.0', changelog: logOk });
pv('1.0.0 without adopted', { version: '1.0.0', changelog: [{ version: '1.0.0', date: '2026-12-20', added: ['first'] }] });
pv('1.0.0 adopted ok', { version: '1.0.0', adopted: { by: 'owner', date: '2026-12-20' }, changelog: [{ version: '1.0.0', date: '2026-12-20', added: ['first'] }] });
pv('1.0.0 adopted by other', { version: '1.0.0', adopted: { by: 'admin', date: '2026-12-20' }, changelog: [{ version: '1.0.0', date: '2026-12-20', added: ['first'] }] });
pv('0.x adopted', { version: '0.1.0', adopted: { by: 'owner', date: '2026-12-20' }, changelog: logOk });
pv('adopted not object', { version: '0.1.0', adopted: 'owner', changelog: logOk });
pv('adopted extra key', { version: '0.1.0', adopted: { by: 'owner', date: '2026-12-20', x: 1 }, changelog: logOk });
pv('adopted bad date 13', { version: '1.0.0', adopted: { by: 'owner', date: '2026-13-40' }, changelog: logOk });
pv('adopted bad date feb 30', { version: '1.0.0', adopted: { by: 'owner', date: '2026-02-30' }, changelog: logOk });
pv('adopted bad date short', { version: '1.0.0', adopted: { by: 'owner', date: '2026-2-3' }, changelog: logOk });
pv('adopted bad date year 99', { version: '1.0.0', adopted: { by: 'owner', date: '0099-01-01' }, changelog: logOk });
pv('adopted date year 100', { version: '1.0.0', adopted: { by: 'owner', date: '0100-01-01' }, changelog: logOk });
pv('adopted date leap 2024', { version: '1.0.0', adopted: { by: 'owner', date: '2024-02-29' }, changelog: logOk });
pv('adopted date non-leap 2023', { version: '1.0.0', adopted: { by: 'owner', date: '2023-02-29' }, changelog: logOk });
pv('changelog missing', { version: '0.1.0' });
pv('changelog not list', { version: '0.1.0', changelog: {} });
pv('changelog empty', { version: '0.1.0', changelog: [] });
pv('changelog entry not object', { version: '0.1.0', changelog: [5] });
pv('changelog entry unknown key', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['x'], extra: 1 }] });
pv('changelog entry bad version', { version: '0.1.0', changelog: [{ version: '0.1', date: '2026-12-20', added: ['x'] }] });
pv('changelog entry version missing', { version: '0.1.0', changelog: [{ date: '2026-12-20', added: ['x'] }] });
pv('changelog entry duplicate', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['x'] }, { version: '0.1.0', date: '2026-12-19', added: ['y'] }] });
pv('changelog entry newer above', { version: '0.2.0', changelog: [{ version: '0.1.0', date: '2026-12-19', added: ['x'] }, { version: '0.2.0', date: '2026-12-20', added: ['y'] }] });
pv('changelog date later above', { version: '0.2.0', changelog: [{ version: '0.2.0', date: '2026-12-19', added: ['y'] }, { version: '0.1.0', date: '2026-12-20', added: ['x'] }] });
pv('changelog first is older', { version: '0.2.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['x'] }, { version: '0.0.9', date: '2026-12-19', added: ['y'] }] });
pv('changelog bad date', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-32', added: ['x'] }] });
pv('changelog added not list', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: 'x' }] });
pv('changelog added empty list', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: [] }] });
pv('changelog line empty', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['  '] }] });
pv('changelog line not string', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: [5] }] });
pv('changelog line too long', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: ['x'.repeat(501)] }] });
pv('changelog says nothing', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20' }] });
pv('changelog added 101 lines', { version: '0.1.0', changelog: [{ version: '0.1.0', date: '2026-12-20', added: Array.from({ length: 101 }, () => 'x') }] });
pv('changelog all three kinds', { version: '0.2.0', changelog: [{ version: '0.2.0', date: '2026-12-20', added: ['a'], changed: ['b'], fixed: ['c'] }, { version: '0.1.0', date: '2026-12-19', added: ['d'] }] });
pv('changelog 201 entries', { version: '0.1.0', changelog: Array.from({ length: 201 }, (_, i) => ({ version: '0.0.' + i, date: '2026-12-20', added: ['x'] })) });

const versionLabel = [
  ['0.3.1', false], ['1.0.0', true], ['1.2.0', false], ['x', false], ['01.2.3', true],
].map(([v, adopted]) => ({ v, adopted, out: Pv.versionLabel(v, adopted) }));
const isVersion = ['0.1.0', '1.0.0', '0.0.0', '01.2.3', '1.2', '1.2.3.4', 'v1.0.0', '', '1.2.3 ', '1.2.-3'].map((v) => ({ v, out: Pv.isVersion(v) }));
const parseVersion = ['0.1.2', '10.20.30', 'x', '01.2.3'].map((v) => ({ v, out: Pv.parseVersion(v) }));
const versionStatus = ['0.1.0', '0.0.9', '1.0.0', '2.3.4', 'x'].map((v) => ({ v, out: Pv.versionStatus(v) }));
const compareVersions = [['0.9.0', '0.10.0'], ['1.0.0', '1.0.0'], ['2.0.0', '1.9.9'], ['0.1.0', 'x'], ['x', '0.1.0']].map(([a, b]) => ({ a, b, out: Pv.compareVersions(a, b) }));
const changelogNewestFirst = [
  { label: 'mixed', list: [{ version: '0.1.0', date: '2026-12-01' }, { version: '0.3.0', date: '2026-12-03' }, { version: 'x' }, 5, null, { version: '0.2.0', date: '2026-12-02' }] },
  { label: 'not a list', list: {} },
].map(({ label, list }) => ({ label, list, out: Pv.changelogNewestFirst(list) }));
const md = [
  '# Changelog',
  '',
  '## 0.2.0 - 2026-12-20',
  '### Added',
  '- a thing',
  '### Changed',
  '- another',
  '* star bullet',
  '## [v0.1.0] - 2026-12-19',
  '- stray bullet with no kind',
  '### Fixed',
  '- a fix',
  '### Weird',
  '## 0.0.1',
  '### Added',
  '- early',
  '',
].join('\n');
const parseChangelogMarkdown = [
  { label: 'sample', md },
  { label: 'empty', md: '' },
  { label: 'kind before heading', md: '### Added\n- x\n## 0.1.0 - 2026-12-20\n### Added\n- y' },
  { label: 'bad version heading', md: '## v1 - 2026-12-20\n### Added\n- x' },
  { label: 'no date', md: '## 0.1.0\n### Added\n- x' },
  { label: 'em dash date', md: '## 0.1.0 — 2026-12-20\n### Fixed\n- x' },
  { label: 'crlf', md: '## 0.1.0 - 2026-12-20\r\n### Added\r\n- x\r\n' },
].map(({ label, md }) => ({ label, md, out: (() => { const r = Pv.parseChangelogMarkdown(md); return { changelog: r.changelog, errors: r.errors }; })() }));
const changelogToMarkdown = [
  { label: 'sample', list: [{ version: '0.2.0', date: '2026-12-20', added: ['a'], changed: ['b'], fixed: ['c'] }, { version: '0.1.0', date: '2026-12-19', added: ['d'] }] },
  { label: 'sorted and filtered', list: [{ version: '0.1.0', date: '2026-12-19', added: ['d'] }, { version: 'x' }, { version: '0.2.0', added: ['a'] }] },
  { label: 'not a list', list: {} },
].map(({ label, list }) => ({ label, list, out: Pv.changelogToMarkdown(list) }));

out.validate = validate;
out.dataBlock = dataBlocks;
out.packver = packver;
out.versionLabel = versionLabel;
out.isVersion = isVersion;
out.parseVersion = parseVersion;
out.versionStatus = versionStatus;
out.compareVersions = compareVersions;
out.changelogNewestFirst = changelogNewestFirst;
out.parseChangelogMarkdown = parseChangelogMarkdown;
out.changelogToMarkdown = changelogToMarkdown;
process.stdout.write(JSON.stringify(out, null, 1) + '\n');
