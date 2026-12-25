// The Node oracle for arrays.js (CadCraft 0.16.0, slice 1/2: the data, the item placement, the blocks): prints the
// JSON fixture `arrays_oracle.json` on stdout. Run from the crate directory:
//   node tests/arrays_oracle.mjs /path/to/app > tests/arrays_oracle.json
// `app` is the CadCraft 0.16.0 `app/` directory (apps/cadcraft/app at tag cadcraft-v0.16.0).
const appArg = process.argv[2] || new URL('../../../../../../js-apps/cadcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const A = await import(new URL('arrays.js', appDir).href);
const { Doc } = await import(new URL('doc.js', appDir).href);

const TAU = Math.PI * 2;
const clone = (x) => JSON.parse(JSON.stringify(x));
// the JS Doc gives every object a random `key`; the port has no keys (vphide mints one when it needs one), so the
// fixture leaves them out.
function strip(o) {
  if (Array.isArray(o)) return o.map(strip);
  if (o && typeof o === 'object') {
    const c = {};
    for (const [k, v] of Object.entries(o)) {
      if (k === 'key') continue;
      c[k] = strip(v);
    }
    return c;
  }
  return o;
}
const cleanOf = (input) => clone(A.cleanArray(input));

const out = {};

// ---------------------------------------------------------------------------
// cleanArray
{
  const cases = [];
  const c = (label, input) => cases.push({ label, input: clone(input), result: cleanOf(input) });
  // rect
  c('rect', { kind: 'rect', src: 'S', bx: 5, by: 6, cols: 3, rows: 2, dx: 20, dy: 15, ang: 0 });
  c('rect: extra keys ignored', { kind: 'rect', cols: 1, rows: 1, dx: 1, dy: 2, junk: true, src: 7 });
  c('rect: ang missing is 0', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 2 });
  c('rect: ang string is 0', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 2, ang: '30' });
  c('rect: bx non-finite-ish string is 0', { kind: 'rect', bx: '7', by: null, cols: 1, rows: 1, dx: 1, dy: 2 });
  c('rect: cols 0', { kind: 'rect', cols: 0, rows: 1, dx: 1, dy: 2 });
  c('rect: cols 1.5', { kind: 'rect', cols: 1.5, rows: 1, dx: 1, dy: 2 });
  c('rect: cols string', { kind: 'rect', cols: '2', rows: 1, dx: 1, dy: 2 });
  c('rect: cols 10001', { kind: 'rect', cols: 10001, rows: 1, dx: 1, dy: 2 });
  c('rect: cols*rows over MAX', { kind: 'rect', cols: 100, rows: 101, dx: 1, dy: 2 });
  c('rect: cols*rows exactly MAX', { kind: 'rect', cols: 100, rows: 100, dx: 1, dy: 2 });
  c('rect: dx missing', { kind: 'rect', cols: 2, rows: 1, dy: 2 });
  c('rect: dy null', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: null });
  c('rect: rows extra rows/dr ignored', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 2, dr: 5 });
  // polar
  c('polar', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 6, fill: TAU });
  c('polar: rot false', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rot: false });
  c('polar: rot 0 is true', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rot: 0 });
  c('polar: rot null is true', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rot: null });
  c('polar: fill 0', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: 0 });
  c('polar: fill over TAU by 2e-9', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU + 2e-9 });
  c('polar: fill over TAU by 1e-9 is clamped', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU + 1e-9 });
  c('polar: fill -TAU', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 5, fill: -TAU });
  c('polar: fill -TAU-1e-9 is clamped', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 5, fill: -TAU - 1e-9 });
  c('polar: items 0', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 0, fill: TAU });
  c('polar: cx missing', { kind: 'polar', bx: 10, by: 0, cy: 0, items: 4, fill: TAU });
  c('polar: rows with dr', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 3, dr: 5 });
  c('polar: rows 1 and dr 5 keeps both', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 1, dr: 5 });
  c('polar: rows 1 and dr 0 drops both', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 1, dr: 0 });
  c('polar: rows 3 without dr', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 3 });
  c('polar: rows 0', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 0, dr: 5 });
  c('polar: a row passes the center', { kind: 'polar', bx: 5, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 2, dr: -10 });
  c('polar: rows inward at the center refused', { kind: 'polar', bx: 0, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 2, dr: -10 });
  c('polar: rows outward from the center allowed', { kind: 'polar', bx: 0, by: 0, cx: 0, cy: 0, items: 4, fill: TAU / 2, rows: 2, dr: 10 });
  c('polar: rows*items over MAX', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 6000, fill: TAU, rows: 2, dr: 5 });
  // path
  const line = { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 };
  c('path: line divide', { kind: 'path', path: line, items: 5, method: 'divide' });
  c('path: line measure', { kind: 'path', path: line, items: 0, sp: 20, method: 'measure' });
  c('path: line measure without sp', { kind: 'path', path: line, items: 0, method: 'measure' });
  c('path: line measure sp 0', { kind: 'path', path: line, items: 0, sp: 0, method: 'measure' });
  c('path: line measure sp negative', { kind: 'path', path: line, items: 0, sp: -5, method: 'measure' });
  c('path: divide items 0', { kind: 'path', path: line, items: 0 });
  c('path: divide items 1', { kind: 'path', path: line, items: 1 });
  c('path: rev truthy number', { kind: 'path', path: line, items: 3, rev: 1 });
  c('path: rev 0 is false', { kind: 'path', path: line, items: 3, rev: 0 });
  c('path: align false', { kind: 'path', path: line, items: 3, align: false });
  c('path: align 0 is true', { kind: 'path', path: line, items: 3, align: 0 });
  c('path: method other is divide', { kind: 'path', path: line, items: 3, method: 'other', sp: 4 });
  c('path: circle', { kind: 'path', path: { type: 'circle', cx: 0, cy: 0, r: 10 }, items: 8, method: 'divide' });
  c('path: arc', { kind: 'path', path: { type: 'arc', cx: 0, cy: 0, r: 10, a0: 0, a1: Math.PI / 2 }, items: 3 });
  c('path: ellipse', { kind: 'path', path: { type: 'ellipse', cx: 0, cy: 0, mx: 10, my: 0, ratio: 0.5, t0: 0, t1: TAU }, items: 4 });
  c('path: poly', { kind: 'path', path: { type: 'poly', closed: false, pts: [{ x: 0, y: 0, b: 0 }, { x: 10, y: 0, b: 0 }] }, items: 2 });
  c('path: bad type', { kind: 'path', path: { type: 'text', x: 0, y: 0, s: 'x', h: 1 }, items: 2 });
  c('path: path missing', { kind: 'path', items: 2 });
  c('path: path array is not a curve', { kind: 'path', path: [], items: 2 });
  c('path: link kept and sliced to 64', { kind: 'path', path: line, items: 2, link: 'k' + 'x'.repeat(70) });
  c('path: link empty dropped', { kind: 'path', path: line, items: 2, link: '' });
  c('path: link number dropped', { kind: 'path', path: line, items: 2, link: 5 });
  c('path: a0 kept', { kind: 'path', path: line, items: 2, a0: 1.25 });
  c('path: a0 null dropped', { kind: 'path', path: line, items: 2, a0: null });
  c('path: rows', { kind: 'path', path: line, items: 3, rows: 2, dr: 4 });
  c('path: rows over MAX', { kind: 'path', path: line, items: 10000, rows: 2, dr: 4 });
  c('path: circle measure items 0', { kind: 'path', path: { type: 'circle', cx: 0, cy: 0, r: 10 }, items: 0, sp: 7, method: 'measure' });
  // src / rep
  c('src sliced to 255', { kind: 'rect', cols: 1, rows: 1, dx: 1, dy: 1, src: 's'.repeat(300) });
  c('rep kept', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 1, rep: { 0: 'A', 1: 'B' } });
  c('rep filters keys and values', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 1, rep: { 2: 'B', 0: 'A', '00001': 'Z', x: 'Q', '123456': 'R', 1: '', 3: 5 } });
  c('rep array is entries', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 1, rep: ['A', 'B'] });
  c('rep value sliced to 255', { kind: 'rect', cols: 1, rows: 1, dx: 1, dy: 1, rep: { 0: 'r'.repeat(300) } });
  c('rep empty dropped', { kind: 'rect', cols: 1, rows: 1, dx: 1, dy: 1, rep: {} });
  c('rep non-object dropped', { kind: 'rect', cols: 1, rows: 1, dx: 1, dy: 1, rep: 'A' });
  // not an array
  c('non-object: null', null);
  c('non-object: array', [1, 2]);
  c('non-object: string', 'rect');
  c('non-object: number', 5);
  c('kind missing', { cols: 1, rows: 1, dx: 1, dy: 1 });
  c('kind unknown', { kind: 'circle', cols: 1, rows: 1, dx: 1, dy: 1 });
  out.clean = cases;
}

// ---------------------------------------------------------------------------
// arrayOf / isArray / withArray
{
  const rectData = A.cleanArray({ kind: 'rect', src: 'S', bx: 5, by: 6, cols: 2, rows: 1, dx: 10, dy: 4, ang: 0 });
  const text = JSON.stringify(rectData);
  const split = (t, n = 200) => {
    const rows = [];
    for (let i = 0; i < t.length; i += n) rows.push([1000, t.slice(i, i + n)]);
    return rows;
  };
  const big = A.cleanArray({ kind: 'rect', src: 'S', bx: 0, by: 0, cols: 2, rows: 1, dx: 1, dy: 1, rep: Object.fromEntries(Array.from({ length: 30 }, (_, i) => [i, 'Block' + i])) });
  const bigText = JSON.stringify(big);
  const enc = (label, entity) => ({ label, entity: clone(entity), raw: (() => { const x = entity?.xd?.CADCRAFT_ARRAY; return Array.isArray(x) ? x.map((r) => String(r?.[1] ?? '')).join('') : ''; })(), result: clone(A.arrayOf(entity)) });
  out.arrayOf = [
    enc('single chunk', { type: 'insert', layer: '0', x: 1, y: 2, block: '*U2', xd: { CADCRAFT_ARRAY: split(text) } }),
    enc('two chunks', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: split(text, 40) } }),
    enc('long data: many chunks', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: split(bigText) } }),
    enc('broken json', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: [[1000, '{"v":1,'], [1000, 'oops']] } }),
    enc('not an insert', { type: 'line', layer: '0', x1: 0, y1: 0, x2: 1, y2: 1, xd: { CADCRAFT_ARRAY: split(text) } }),
    enc('no xd', { type: 'insert', layer: '0', block: '*U2', x: 0, y: 0 }),
    enc('xd without the key', { type: 'insert', layer: '0', block: '*U2', xd: { OTHER: split(text) } }),
    enc('xd key not an array', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: text } }),
    enc('row with a missing value joins nothing', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: [[1000], [1000, text]] } }),
    enc('row null', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: [null, [1000, text]] } }),
    enc('row with another code still read', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: [[1001, text]] } }),
    enc('data that is not an array', { type: 'insert', layer: '0', block: '*U2', xd: { CADCRAFT_ARRAY: [[1000, '{"v":1,"kind":"nope"}']] } }),
  ];
  const e0 = { type: 'insert', layer: '0', block: '*U2', x: 1, y: 2 };
  const w = (label, entity, data, extra = {}) => ({ label, entity: clone(entity), data: data ? clone(data) : null, result: clone(strip(A.withArray(entity, data))), ...extra });
  out.withArray = [
    w('plain entity', e0, rectData),
    w('keeps other xd', { ...e0, xd: { OTHER: [[1000, 'x']] } }, rectData),
    w('key keeps its place', { ...e0, xd: { CADCRAFT_ARRAY: [[1000, 'old']], OTHER: [[1000, 'x']] } }, big),
    w('removes the key, keeps other xd', { ...e0, xd: { CADCRAFT_ARRAY: [[1000, 'old']], OTHER: [[1000, 'x']] } }, null),
    w('removes the empty xd', { ...e0, xd: { CADCRAFT_ARRAY: [[1000, 'old']] } }, null),
    w('null on no xd leaves it alone', e0, null),
    w('long data chunks at 200', e0, big, { chunks: split(JSON.stringify(big)).map((r) => r[1]) }),
  ];
}

// ---------------------------------------------------------------------------
// pathSampler
{
  const cases = [];
  const p = (label, path, rev, samples) => {
    const S = A.pathSampler(path, rev);
    if (!S) {
      cases.push({ label, path: clone(path), rev: !!rev, result: null });
      return;
    }
    const ss = samples.map((f) => (f === 'len' ? S.length : f));
    cases.push({
      label, path: clone(path), rev: !!rev,
      result: { length: S.length, closed: S.closed, at: ss.map((s) => ({ s, ...S.at(s) })) },
    });
  };
  const line = { type: 'line', x1: 0, y1: 0, x2: 10, y2: 0 };
  p('line', line, false, [-5, 0, 2.5, 10, 15]);
  p('line reversed', line, true, [0, 2.5, 10]);
  p('line at an angle', { type: 'line', x1: 1, y1: 1, x2: 4, y2: 5 }, false, [0, 2.5, 'len']);
  p('zero-length line', { type: 'line', x1: 0, y1: 0, x2: 0, y2: 0 }, false, [0]);
  p('circle', { type: 'circle', cx: 10, cy: 10, r: 5 }, false, [0, 'len', 4, 40, -3]);
  p('circle reversed', { type: 'circle', cx: 10, cy: 10, r: 5 }, true, [0, 4, 'len']);
  p('arc', { type: 'arc', cx: 0, cy: 0, r: 10, a0: 0, a1: Math.PI / 2 }, false, [0, 5, 20]);
  p('arc reversed', { type: 'arc', cx: 0, cy: 0, r: 10, a0: 0, a1: Math.PI / 2 }, true, [0, 5]);
  p('ellipse full', { type: 'ellipse', cx: 0, cy: 0, mx: 10, my: 0, ratio: 0.5, t0: 0, t1: TAU }, false, [0, 5, 'len']);
  p('ellipse partial', { type: 'ellipse', cx: 0, cy: 0, mx: 10, my: 3, ratio: 0.5, t0: 0.2, t1: 1.2 }, false, [0, 2, 'len']);
  p('ellipse over a full turn', { type: 'ellipse', cx: 0, cy: 0, mx: 10, my: 0, ratio: 0.5, t0: 1, t1: 1 + TAU + 0.5 }, false, [0, 'len']);
  p('poly open with a bulge', { type: 'poly', closed: false, pts: [{ x: 0, y: 0, b: 0 }, { x: 10, y: 0, b: 0.5 }, { x: 10, y: 10, b: 0 }] }, false, [0, 3, 'len']);
  p('poly closed', { type: 'poly', closed: true, pts: [{ x: 0, y: 0, b: 0 }, { x: 10, y: 0, b: 0 }, { x: 10, y: 10, b: 0 }] }, false, [0, 7, 'len']);
  p('poly closed reversed', { type: 'poly', closed: true, pts: [{ x: 0, y: 0, b: 0 }, { x: 10, y: 0, b: 0 }, { x: 10, y: 10, b: 0 }] }, true, [0, 7]);
  p('poly with equal points', { type: 'poly', closed: false, pts: [{ x: 0, y: 0, b: 0 }, { x: 0, y: 0, b: 0 }, { x: 10, y: 0, b: 0 }] }, false, [0, 5, 10]);
  p('poly one point', { type: 'poly', closed: false, pts: [{ x: 0, y: 0, b: 0 }] }, false, [0]);
  p('not a curve', { type: 'text', x: 0, y: 0, s: 'hi', h: 1 }, false, [0]);
  p('point', { type: 'point', x: 1, y: 1 }, false, [0]);
  out.pathSampler = cases;
}

// ---------------------------------------------------------------------------
// itemCount / itemMatrices
{
  const datas = {
    rect: A.cleanArray({ kind: 'rect', src: 'S', bx: 5, by: 6, cols: 3, rows: 2, dx: 20, dy: 15, ang: 0 }),
    rectAng: A.cleanArray({ kind: 'rect', src: 'S', bx: 0, by: 0, cols: 2, rows: 2, dx: 10, dy: 5, ang: Math.PI / 6 }),
    polar: A.cleanArray({ kind: 'polar', src: 'S', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: TAU, rot: true }),
    polarHalf: A.cleanArray({ kind: 'polar', src: 'S', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: TAU / 2, rot: false }),
    polarRows: A.cleanArray({ kind: 'polar', src: 'S', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: TAU / 2, rot: true, rows: 2, dr: 5 }),
    polarAtCenter: A.cleanArray({ kind: 'polar', src: 'S', bx: 0, by: 0, cx: 0, cy: 0, items: 4, fill: TAU }),
    pathLine: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 5, method: 'divide' }),
    pathMeasure: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 0, sp: 30, method: 'measure' }),
    pathMeasureLess: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 2, sp: 20, method: 'measure' }),
    pathMeasureMore: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 9, sp: 20, method: 'measure' }),
    pathCircle: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'circle', cx: 0, cy: 0, r: 10 }, items: 0, sp: 7, method: 'measure' }),
    pathCircle3: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'circle', cx: 0, cy: 0, r: 10 }, items: 3, sp: 7, method: 'measure' }),
    pathRows: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 3, method: 'divide', rows: 2, dr: 4 }),
    pathAlignOff: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 2, method: 'divide', align: false }),
    pathRev: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 2, method: 'divide', rev: true }),
    pathA0: A.cleanArray({ kind: 'path', src: 'S', bx: 7, by: 3, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 2, method: 'divide', a0: 0.5 }),
    pathCircleDivide: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'circle', cx: 0, cy: 0, r: 10 }, items: 4, method: 'divide' }),
    pathPoly: A.cleanArray({ kind: 'path', src: 'S', bx: 0, by: 0, path: { type: 'poly', closed: false, pts: [{ x: 0, y: 0, b: 0 }, { x: 50, y: 0, b: 0 }, { x: 50, y: 50, b: 0 }] }, items: 3, method: 'divide' }),
  };
  out.itemCount = Object.entries(datas).map(([label, data]) => ({ label, data: clone(data), result: A.itemCount(data) }));
  out.itemMatrices = Object.entries(datas).map(([label, data]) => ({ label, data: clone(data), result: clone(A.itemMatrices(data)) }));
}

// ---------------------------------------------------------------------------
// anonName
{
  const cases = [];
  const c = (label, names) => {
    const d = new Doc();
    d.change('setup', () => {
      for (const n of names) d.defineBlock({ name: n, base: { x: 0, y: 0 }, entities: [] });
    });
    cases.push({ label, names, result: A.anonName(d) });
  };
  c('empty', []);
  c('one', ['*U1']);
  c('follows the highest', ['*U3', '*U1', '*U2']);
  c('lower-case u counts', ['*u7']);
  c('gap after the highest is not used', ['*U2', '*U10', '*U3']);
  c('non-matching names ignored', ['foo', '*U1a', '*X5']);
  c('leading zeros count', ['*U007']);
  c('other names do not matter', ['Block', 'A', '*U4']);
  out.anonName = cases;
}

// ---------------------------------------------------------------------------
// boundsOf / refMatrix
{
  const blk = (name, entities) => [name, { name, base: { x: 0, y: 0 }, entities }];
  const blocks = new Map([blk('B1', [{ type: 'line', layer: '0', color: 0, x1: -2, y1: -3, x2: 4, y2: 5 }])]);
  const cases = [];
  const c = (label, ents, bl) => {
    const got = A.boundsOf(ents, bl || new Map());
    cases.push({ label, entities: clone(ents), blocks: bl ? [...bl].map(([k, v]) => ({ name: k, base: v.base, entities: v.entities })) : [], result: got ? { minX: got.minX, minY: got.minY, maxX: got.maxX, maxY: got.maxY } : null });
  };
  c('two lines', [{ type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 }, { type: 'line', layer: '0', x1: -5, y1: 2, x2: 3, y2: 8 }]);
  c('circle', [{ type: 'circle', layer: '0', cx: 10, cy: 10, r: 5 }]);
  c('arc quarter', [{ type: 'arc', layer: '0', cx: 0, cy: 0, r: 10, a0: 0, a1: Math.PI / 2 }]);
  c('empty', []);
  c('unknown object skipped', [{ type: 'nope', layer: '0', x: 1 }, { type: 'line', layer: '0', x1: 1, y1: 2, x2: 3, y2: 4 }]);
  c('insert through its block', [{ type: 'insert', layer: '0', block: 'B1', x: 10, y: 0, sx: 1, sy: 1, rot: 0 }], blocks);
  c('insert with a missing block', [{ type: 'insert', layer: '0', block: 'NOPE', x: 1, y: 1, sx: 1, sy: 1, rot: 0 }]);
  out.boundsOf = cases;

  const mCases = [];
  const m = (label, e, data) => mCases.push({ label, entity: clone(e), data: clone(data), result: clone(A.refMatrix(e, data)) });
  const data = A.cleanArray({ kind: 'rect', src: 'S', bx: 5, by: 6, cols: 2, rows: 1, dx: 10, dy: 4 });
  m('plain', { type: 'insert', layer: '0', block: '*U2', x: 0, y: 0, sx: 1, sy: 1, rot: 0 }, data);
  m('placed, scaled, turned', { type: 'insert', layer: '0', block: '*U2', x: 100, y: -20, sx: 2, sy: 3, rot: 0.5 }, data);
  m('missing sx/sy/rot', { type: 'insert', layer: '0', block: '*U2', x: 1, y: 2 }, data);
  m('negative scale', { type: 'insert', layer: '0', block: '*U2', x: 0, y: 0, sx: -1, sy: 1, rot: Math.PI / 4 }, data);
  out.refMatrix = mCases;
}

// ---------------------------------------------------------------------------
// linkToken / withLinkToken / pathShape
{
  const lk = (label, entity) => ({ label, entity: clone(entity), result: A.linkToken(entity) });
  out.linkToken = [
    lk('token', { type: 'line', x1: 0, y1: 0, x2: 1, y2: 1, xd: { CADCRAFT_ALINK: [[1000, 'kabc']] } }),
    lk('not an array', { type: 'line', xd: { CADCRAFT_ALINK: 'kabc' } }),
    lk('empty array', { type: 'line', xd: { CADCRAFT_ALINK: [] } }),
    lk('null first row', { type: 'line', xd: { CADCRAFT_ALINK: [null] } }),
    lk('empty string', { type: 'line', xd: { CADCRAFT_ALINK: [[1000, '']] } }),
    lk('number token', { type: 'line', xd: { CADCRAFT_ALINK: [[1000, 5]] } }),
    lk('row not an array', { type: 'line', xd: { CADCRAFT_ALINK: ['ab'] } }),
    lk('no xd', { type: 'line' }),
    lk('otherwise', { type: 'circle', xd: { CADCRAFT_ALINK: [[1000, 'kz']], OTHER: [[1000, 'y']] } }),
  ];
  const tokCases = [];
  const t = (label, e, tok) => tokCases.push({ label, entity: clone(e), token: tok, result: clone(strip(A.withLinkToken(e, tok))) });
  t('no xd', { type: 'line', layer: '0', x1: 0, y1: 0, x2: 1, y2: 1 }, 'k1');
  t('keeps other xd', { type: 'line', layer: '0', xd: { OTHER: [[1000, 'x']] } }, 'k2');
  t('replaces the token in place', { type: 'line', layer: '0', xd: { CADCRAFT_ALINK: [[1000, 'old']], OTHER: [[1000, 'x']] } }, 'k3');
  t('appends after other xd', { type: 'line', layer: '0', xd: { OTHER: [[1000, 'x']] } }, 'k4');
  out.withLinkToken = tokCases;

  out.pathShape = [
    { label: 'strips the styling and identity', entity: { type: 'line', id: 7, key: 'k', handle: 'FF', layer: 'W', color: '#ff0000', lt: 'DASHED', lw: 0.5, tr: true, xd: { A: [[1000, 'x']] }, x1: 0, y1: 0, x2: 10, y2: 0 }, result: clone(A.pathShape({ type: 'line', id: 7, key: 'k', handle: 'FF', layer: 'W', color: '#ff0000', lt: 'DASHED', lw: 0.5, tr: true, xd: { A: [[1000, 'x']] }, x1: 0, y1: 0, x2: 10, y2: 0 })) },
    { label: 'keeps the geometry keys', entity: { type: 'circle', cx: 1, cy: 2, r: 3, layer: '0', xd: { B: [[1000, 'y']] } }, result: clone(A.pathShape({ type: 'circle', cx: 1, cy: 2, r: 3, layer: '0', xd: { B: [[1000, 'y']] } })) },
    { label: 'poly', entity: { type: 'poly', closed: true, pts: [{ x: 0, y: 0, b: 0 }, { x: 1, y: 0, b: 0.2 }], layer: '0', lw: 2 }, result: clone(A.pathShape({ type: 'poly', closed: true, pts: [{ x: 0, y: 0, b: 0 }, { x: 1, y: 0, b: 0.2 }], layer: '0', lw: 2 })) },
  ];
}

// ---------------------------------------------------------------------------
// the Doc-level functions: makeArray, syncArray, healArray, explodeArray
{
  const snapshot = (d) => ({
    entities: d.all().map(strip),
    blocks: [...d.blocks].map(([k, b]) => ({ name: k, base: { x: b.base.x, y: b.base.y }, entities: b.entities.map(strip) })),
  });
  const mkDoc = (setup) => {
    const d = new Doc();
    d.change('setup', () => setup(d));
    return d;
  };
  const addAll = (d, ents) => ents.map((e) => d.add(e).id);

  // makeArray
  const make = [];
  {
    const lines = () => [
      { type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 },
      { type: 'line', layer: '0', x1: 0, y1: 10, x2: 10, y2: 10 },
    ];
    const m = (label, ents, a, preset) => {
      const d = mkDoc((doc) => {
        if (preset) preset(doc);
        addAll(doc, ents);
      });
      const ids = d.all().map((e) => e.id);
      let made;
      d.change('op', () => {
        made = A.makeArray(d, ids.map((id) => d.get(id)), clone(a));
      });
      make.push({ label, entities: clone(ents), preset: preset ? (() => { const p = new Doc(); p.change('s', () => preset(p)); return snapshot(p).blocks; })() : [], a: clone(a), result: made ? strip(made) : null, after: snapshot(d) });
    };
    m('rect from the middle of the objects', lines(), { kind: 'rect', cols: 3, rows: 2, dx: 20, dy: 15, ang: 0 });
    m('rect with a base point, layer from the first object',
      [{ type: 'line', layer: 'WALLS', x1: 0, y1: 0, x2: 4, y2: 0 }, { type: 'line', layer: 'WALLS', x1: 0, y1: 2, x2: 4, y2: 2 }],
      { kind: 'rect', bx: 2, by: 1, cols: 2, rows: 1, dx: 8, dy: 0, ang: 0 });
    m('rect with a handle key', [{ type: 'line', layer: '0', x1: 0, y1: 0, x2: 1, y2: 1, handle: 'FF', key: 'kk' }], { kind: 'rect', cols: 2, rows: 1, dx: 3, dy: 0, ang: 0 });
    m('polar with rows', lines(), { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: Math.PI, rot: true, rows: 2, dr: 5 });
    m('polar without rot', lines(), { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 2, fill: Math.PI, rot: false });
    m('path: base is the start of the curve', lines(), { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 3, method: 'divide' });
    m('path: measure', lines(), { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 0, sp: 45, method: 'measure' });
    m('path: link and a0 kept', lines(), { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 2, method: 'divide', link: 'kkey', a0: 0.25, bx: 3, by: 4 });
    m('replaced item', lines(), { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0, rep: { 1: 'B1' } },
      (doc) => doc.defineBlock({ name: 'B1', base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r: 3 }] }));
    m('replaced item to a missing block falls back to the source', lines(), { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0, rep: { 1: 'GONE' } });
    m('nothing to array', [], { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 });
    m('refused numbers', lines(), { kind: 'rect', cols: 100, rows: 101, dx: 10, dy: 0, ang: 0 });
    m('bad path', lines(), { kind: 'path', path: { type: 'text', x: 0, y: 0 }, items: 2, method: 'divide' });
    m('a non-object leaves the numbers alone', lines(), { kind: 'circle', cx: 1, cy: 1 });
    m('entities without bounds use 0,0 as the base', [{ type: 'nope', layer: '0' }, { type: 'nope', layer: '0', x: 3 }], { kind: 'rect', cols: 2, rows: 1, dx: 5, dy: 0, ang: 0 });
  }
  out.makeArray = make;

  // syncArray / healArray: the setup is a snapshot of the drawing (blocks and model objects, ids and keys
  // stripped); the operation is replayed on it. `target` is the setup entity's index in the model.
  const stripIds = (o) => {
    if (Array.isArray(o)) return o.map(stripIds);
    if (o && typeof o === 'object') {
      const c = {};
      for (const [k, v] of Object.entries(o)) {
        if (k === 'key' || k === 'id') continue;
        c[k] = stripIds(v);
      }
      return c;
    }
    return o;
  };
  const lean = (d) => ({ entities: d.all().map((e) => stripIds(strip(e))), blocks: snapshot(d).blocks });
  const sync = [];
  {
    const s = (label, setup, spec) => {
      const d = mkDoc(setup);
      const before = lean(d);
      const target = spec.target ?? 0;
      const tid = d.all()[target].id;
      let got;
      d.change('op', () => {
        let e = d.get(tid);
        if (spec.patch) {
          const a = A.arrayOf(e);
          d.update(e.id, A.withArray(e, { ...a, ...spec.patch }));
          e = d.get(tid);
        }
        got = spec.kind === 'heal' ? A.healArray(d, e) : A.syncArray(d, e, d.space, spec.exclude ? new Set(spec.exclude) : null);
      });
      sync.push({ label, setup: before, op: { kind: spec.kind, target, patch: spec.patch || null, exclude: spec.exclude || null }, result: got ? stripIds(strip(got)) : null, after: lean(d) });
    };
    const arrDoc = (doc, a, preset) => {
      if (preset) preset(doc);
      const id = doc.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 }).id;
      doc.add({ type: 'line', layer: '0', x1: 0, y1: 5, x2: 10, y2: 5 });
      return A.makeArray(doc, [doc.get(id), doc.get(id + 1)], a);
    };
    const healSetup = (src, rep, extraBlocks = []) => (d) => {
      d.defineBlock({ name: '*U1', base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r: 2 }] });
      for (const [n, r] of extraBlocks) d.defineBlock({ name: n, base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r }] });
      d.defineBlock({ name: '*U2', base: { x: 0, y: 0 }, entities: [
        { type: 'insert', layer: '0', color: 0, block: '*U1', x: 0, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'insert', layer: '0', color: 0, block: '*U5', x: 10, y: 0, sx: 1, sy: 1, rot: 0 },
      ] });
      d.add({ type: 'insert', layer: '0', color: null, block: '*U2', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src, bx: 0, by: 0, cols: 2, rows: 1, dx: 10, dy: 0, ang: 0, ...(rep ? { rep } : {}) })]] } });
    };
    s('numbers changed: the block is built again', (d) => arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 }),
      { kind: 'sync', patch: { cols: 4 } });
    s('shared array block: the reference parts ways', (d) => {
      const e = arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 });
      d.add({ ...e, id: undefined, key: undefined });
    }, { kind: 'sync', patch: { cols: 3 } });
    s('missing source block: the reference stays', (d) => {
      d.defineBlock({ name: '*U2', base: { x: 0, y: 0 }, entities: [{ type: 'insert', layer: '0', color: 0, block: '*U1', x: 10, y: 0, sx: 1, sy: 1, rot: 0 }] });
      d.add({ type: 'insert', layer: '0', color: null, block: '*U2', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'polar', src: '*U1', bx: 10, by: 0, cx: 0, cy: 0, items: 2, fill: Math.PI, rot: true })]] } });
    }, { kind: 'sync' });
    s('block names healed: src and rep', healSetup('*Uold', { 1: '*Ugone' }, [['*U5', 7]]), { kind: 'sync' });
    s('rep dropped when its item is the source and the block is gone', (d) => {
      d.defineBlock({ name: '*U1', base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r: 2 }] });
      d.defineBlock({ name: '*U2', base: { x: 0, y: 0 }, entities: [
        { type: 'insert', layer: '0', color: 0, block: '*U1', x: 0, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'insert', layer: '0', color: 0, block: '*U1', x: 10, y: 0, sx: 1, sy: 1, rot: 0 },
      ] });
      d.add({ type: 'insert', layer: '0', color: null, block: '*U2', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src: '*U1', bx: 0, by: 0, cols: 2, rows: 1, dx: 10, dy: 0, ang: 0, rep: { 0: '*Ugone' } })]] } });
    }, { kind: 'sync' });
    s('exclude keeps a replacement mapped to its old name', healSetup('*U1', { 1: '*Uold' }, [['*U5', 7], ['*Uold', 9]]), { kind: 'sync', exclude: ['*U5'] });
    s('healArray: same numbers return the entity', (d) => arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 }), { kind: 'heal' });
    s('healArray: renamed blocks are put right', (d) => {
      d.defineBlock({ name: '*U1', base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r: 2 }] });
      d.defineBlock({ name: '*U2', base: { x: 0, y: 0 }, entities: [{ type: 'insert', layer: '0', color: 0, block: '*U1', x: 5, y: 0, sx: 1, sy: 1, rot: 0 }] });
      d.add({ type: 'insert', layer: '0', color: null, block: '*U2', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'polar', src: '*Unope', bx: 5, by: 0, cx: 0, cy: 0, items: 2, fill: Math.PI, rot: true })]] } });
    }, { kind: 'heal' });
    s('healArray: not an array', (d) => { d.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 1, y2: 1 }); }, { kind: 'heal' });
  }
  out.syncArray = sync;

  // explodeArray
  const explode = [];
  {
    const x = (label, setup, target = 0) => {
      const d = mkDoc(setup);
      const before = lean(d);
      const tid = d.all()[target].id;
      let got;
      d.change('op', () => { got = A.explodeArray(d, d.get(tid)); });
      explode.push({ label, setup: before, target, result: got ? got.map(stripIds) : null, after: lean(d) });
    };
    x('rect of lines', (d) => {
      const id = d.add({ type: 'line', layer: 'W', color: 7, x1: 0, y1: 0, x2: 10, y2: 0 }).id;
      A.makeArray(d, [d.get(id)], { kind: 'rect', cols: 3, rows: 1, dx: 20, dy: 0, ang: 0 });
    });
    x('layer 0 and color 0 take the reference layer and colour', (d) => {
      d.defineBlock({ name: 'SRC', base: { x: 0, y: 0 }, entities: [
        { type: 'line', layer: '0', color: 0, x1: 0, y1: 0, x2: 5, y2: 0 },
        { type: 'line', layer: 'A', color: 5, x1: 0, y1: 1, x2: 5, y2: 1 },
        { type: 'line', layer: '0', x1: 0, y1: 2, x2: 5, y2: 2 },
        { type: 'circle', layer: '0', color: null, cx: 0, cy: 0, r: 1 },
      ] });
      d.defineBlock({ name: 'ARR', base: { x: 0, y: 0 }, entities: [
        { type: 'insert', layer: '0', color: 0, block: 'SRC', x: 0, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'insert', layer: '0', color: 0, block: 'SRC', x: 100, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'insert', layer: '0', color: 0, block: 'MISSING', x: 50, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'circle', layer: '0', color: 0, cx: 7, cy: 8, r: 2 },
      ] });
      d.add({ type: 'insert', layer: 'REF', color: 9, block: 'ARR', x: 1, y: 2, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src: 'SRC', bx: 0, by: 0, cols: 2, rows: 1, dx: 100, dy: 0, ang: 0 })]] } });
    });
    x('colour 0 takes the reference colour; a reference without one gives null', (d) => {
      d.defineBlock({ name: 'SRC', base: { x: 0, y: 0 }, entities: [{ type: 'line', layer: '0', color: 0, x1: 0, y1: 0, x2: 5, y2: 0 }] });
      d.defineBlock({ name: 'ARR', base: { x: 0, y: 0 }, entities: [{ type: 'insert', layer: '0', color: 0, block: 'SRC', x: 0, y: 0, sx: 1, sy: 1, rot: 0 }] });
      d.add({ type: 'insert', layer: 'REF', color: null, block: 'ARR', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src: 'SRC', bx: 0, by: 0, cols: 1, rows: 1, dx: 10, dy: 0, ang: 0 })]] } });
    });
    x('not an array', (d) => { d.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 1, y2: 1 }); });
    x('array block missing', (d) => {
      d.add({ type: 'insert', layer: '0', color: null, block: 'NOPE', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src: 'SRC', bx: 0, by: 0, cols: 1, rows: 1, dx: 10, dy: 0, ang: 0 })]] } });
    });
    x('reversed sub-block points at its own block', (d) => {
      d.defineBlock({ name: 'SRC', base: { x: 0, y: 0 }, entities: [{ type: 'line', layer: '0', color: 0, x1: 0, y1: 0, x2: 5, y2: 0 }] });
      d.defineBlock({ name: 'B1', base: { x: 0, y: 0 }, entities: [{ type: 'line', layer: '0', color: 3, x1: 0, y1: 0, x2: 2, y2: 0 }] });
      d.defineBlock({ name: 'ARR', base: { x: 0, y: 0 }, entities: [
        { type: 'insert', layer: '0', color: 0, block: 'SRC', x: 0, y: 0, sx: 1, sy: 1, rot: 0 },
        { type: 'insert', layer: '0', color: 0, block: 'B1', x: 20, y: 0, sx: 1, sy: 1, rot: 0 },
      ] });
      d.add({ type: 'insert', layer: 'REF', color: 4, block: 'ARR', x: 0, y: 0, sx: 1, sy: 1, rot: 0, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'rect', src: 'SRC', bx: 0, by: 0, cols: 2, rows: 1, dx: 20, dy: 0, ang: 0, rep: { 1: 'B1' } })]] } });
    });
  }
  out.explodeArray = explode;
}

process.stdout.write(JSON.stringify(out, null, 1) + '\n');