// The Node oracle for arrays.js / arrays-cmd.js slice 2/2 of CadCraft 0.16.0 (1.0 ORS.2): the curve link pass and the
// edit hook, item swapping, graphs of grips, plain copies, `fromPlain`, and `arrayAssocOn` / `setArrayAssoc`. Prints
// the JSON fixture `arrays2_oracle.json` on stdout. Run from the crate directory:
//   node tests/arrays2_oracle.mjs /path/to/app > tests/arrays2_oracle.json
// `app` is the CadCraft 0.16.0 `app/` directory (apps/cadcraft/app at tag cadcraft-v0.16.0).
const appArg = process.argv[2] || new URL('../../../../../../js-apps/cadcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const A = await import(new URL('arrays.js', appDir).href);
const { Doc } = await import(new URL('doc.js', appDir).href);
// the edit hook arrays-cmd.js adds when it loads (`Doc.editHooks.add(arrayHook)`); no commands are imported here
Doc.editHooks.add(A.arrayHook);

const TAU = Math.PI * 2;
const clone = (x) => JSON.parse(JSON.stringify(x));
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
function stripIds(o) {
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
}

const out = {};
const snapshot = (d) => ({
  entities: d.all().map((e) => stripIds(strip(e))),
  blocks: [...d.blocks].map(([k, b]) => ({ name: k, base: { x: b.base.x, y: b.base.y }, entities: b.entities.map(strip) })),
});
const lean = (d) => ({ entities: d.all().map((e) => stripIds(strip(e))), blocks: snapshot(d).blocks });
const mkDoc = (setup) => {
  const d = new Doc();
  d.change('setup', () => setup(d));
  return d;
};

// ---------------------------------------------------------------------------
// fromPlain
{
  const cases = [];
  const c = (label, q) => cases.push({ label, q: clone(q), result: clone(A.fromPlain(q)) });
  c('rect', { kind: 'rect', cols: 3, rows: 2, dx: 10, dy: 5 });
  c('rect: other keys ignored', { kind: 'rect', cols: 2, rows: 1, dx: 1, dy: 2, center: { x: 9, y: 9 }, items: 5 });
  c('polar: full default', { kind: 'polar', center: { x: 4, y: 5 }, items: 6, fill: TAU, rotate: true });
  c('polar: rotate false', { kind: 'polar', center: { x: 0, y: 0 }, items: 4, fill: Math.PI, rotate: false });
  c('polar: rows and dr', { kind: 'polar', center: { x: 1, y: 2 }, items: 3, fill: Math.PI, rotate: true, rows: 3, dr: 7 });
  c('polar: rows 0 and dr 0 default to 1 and 0', { kind: 'polar', center: { x: 0, y: 0 }, items: 3, fill: Math.PI, rows: 0, dr: 0 });
  c('polar: missing rotate is true', { kind: 'polar', center: { x: 2, y: 3 }, items: 2, fill: Math.PI });
  c('no kind is polar', { center: { x: 1, y: 2 }, items: 2, fill: TAU });
  out.fromPlain = cases;
}

// ---------------------------------------------------------------------------
// arrayAssocOn / setArrayAssoc (the engine's own switch)
{
  const seen = [];
  const run = (label, initial, op, on, fn) => {
    const e = clone(initial);
    seen.push({ label, initial: clone(initial), op, on: on ?? null, result: fn(e), after: clone(e) });
  };
  run('starts false', {}, 'get', null, (e) => A.arrayAssocOn(e));
  run('set on', {}, 'set', true, (e) => A.setArrayAssoc(e, true));
  run('already set true stays', { arrayAssoc: true }, 'get', null, (e) => A.arrayAssocOn(e));
  run('set off', { arrayAssoc: true }, 'set', false, (e) => A.setArrayAssoc(e, false));
  out.arrayAssoc = seen;
}

// ---------------------------------------------------------------------------
// arrayCopies, arrayGrips, arrayGripMove, itemAt, replaceItems (a prepared drawing)
{
  // a drawing with one rectangular array of two lines: the reference is model object 0, its source block is *U1 and
  // its array block is *U2
  const arrDoc = (doc, a, extra) => {
    const id = doc.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 }).id;
    doc.add({ type: 'line', layer: '0', x1: 0, y1: 5, x2: 10, y2: 5 });
    const e = A.makeArray(doc, [doc.get(id), doc.get(id + 1)], a);
    if (extra && e) extra(doc, e);
    return e;
  };
  const base = mkDoc((d) => arrDoc(d, { kind: 'rect', cols: 3, rows: 2, dx: 20, dy: 15, ang: 0 }));
  const ref0 = stripIds(strip(base.all()[0]));
  const polarDoc = mkDoc((d) => arrDoc(d, { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 5, fill: Math.PI / 2, rot: true }));
  const polarRef = stripIds(strip(polarDoc.all()[0]));
  const polarRowsDoc = mkDoc((d) => arrDoc(d, { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 4, fill: Math.PI, rot: false, rows: 3, dr: 5 }));
  const polarRowsRef = stripIds(strip(polarRowsDoc.all()[0]));
  const pathDoc = mkDoc((d) => arrDoc(d, { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 5, method: 'divide', align: true }));
  const pathRef = stripIds(strip(pathDoc.all()[0]));
  const pathRowsDoc = mkDoc((d) => arrDoc(d, { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 4, method: 'divide', align: true, rows: 2, dr: 5 }));
  const pathRowsRef = stripIds(strip(pathRowsDoc.all()[0]));

  const ents = [
    { type: 'line', layer: 'A', x1: 0, y1: 0, x2: 3, y2: 0 },
    { type: 'circle', layer: 'B', cx: 1, cy: 2, r: 1 },
  ];
  const copies = [];
  const cp = (label, a, limit) => {
    const data = A.cleanArray(a);
    const got = A.arrayCopies(ents, data, limit);
    copies.push({ label, a: clone(a), ents: clone(ents), limit: limit ?? null, result: got === null ? null : got.map(stripIds) });
  };
  cp('rect', { kind: 'rect', cols: 2, rows: 2, dx: 10, dy: 5, ang: 0 });
  cp('rect rotated axis', { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 5, ang: Math.PI / 2 });
  cp('polar', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: Math.PI / 2, rot: true });
  cp('polar upright', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: Math.PI / 2, rot: false });
  cp('polar rows', { kind: 'polar', bx: 10, by: 0, cx: 0, cy: 0, items: 3, fill: Math.PI, rot: true, rows: 2, dr: 5 });
  cp('path', { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 3, method: 'divide', align: true });
  cp('path measure', { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 0, sp: 30, method: 'measure', align: true });
  cp('path rows', { kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, items: 3, method: 'divide', align: true, rows: 2, dr: 5 });
  cp('limit hit', { kind: 'rect', cols: 3, rows: 1, dx: 10, dy: 0, ang: 0 }, 4);
  cp('limit exactly at', { kind: 'rect', cols: 3, rows: 1, dx: 10, dy: 0, ang: 0 }, 4);
  out.arrayCopies = copies;

  // grips: [{ x, y, key }]
  const grips = [];
  const gr = (label, e) => grips.push({ label, entity: clone(e), result: clone(A.arrayGrips(e)) });
  gr('rect 3x2', ref0);
  gr('polar full', polarRef);
  gr('polar partial', polarRef.kind ? { ...polarRef, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'polar', src: '*U1', bx: 10, by: 0, cx: 0, cy: 0, items: 5, fill: Math.PI / 2, rot: true })]] } } : polarRef);
  gr('polar rows', polarRowsRef);
  gr('path rows', pathRowsRef);
  gr('not an array', { type: 'insert', layer: '0', block: 'B', x: 1, y: 2, sx: 1, sy: 1, rot: 0 });
  out.arrayGrips = grips;

  // grip moves: the array with its numbers changed, or null
  const moves = [];
  const mv = (label, e, key, to) => moves.push({ label, entity: clone(e), key, to, result: stripIds(A.arrayGripMove(e, key, to)) });
  mv('rect dx', ref0, 'arr:dx', { x: 25, y: 0 });
  mv('rect dy', ref0, 'arr:dy', { x: 20, y: 30 });
  mv('rect cols', ref0, 'arr:cols', { x: 55, y: 0 });
  mv('rect rows', ref0, 'arr:rows', { x: 0, y: 40 });
  mv('rect dx from the base point transforms', ref0, 'arr:dx', { x: 20, y: 0 });
  mv('rect unknown key', ref0, 'arr:zzz', { x: 1, y: 1 });
  mv('rect p key is not the hook', ref0, 'p', { x: 1, y: 1 });
  mv('polar items', polarRef, 'arr:items', { x: 0, y: 10 });
  mv('polar fill', polarRef, 'arr:fill', { x: 0, y: 10 });
  mv('polar move too small', polarRef, 'arr:items', { x: 10, y: 0 });
  mv('polar rows dr', polarRowsRef, 'arr:dy', { x: 15, y: 0 });
  mv('polar rows count', polarRowsRef, 'arr:rows', { x: 17, y: 0 });
  mv('path rows dr', pathRowsRef, 'arr:dy', { x: 50, y: 7 });
  mv('path rows count', pathRowsRef, 'arr:rows', { x: 50, y: 12 });
  mv('path sp divide', pathRef, 'arr:sp', { x: 30, y: 0 });
  mv('path sp measure', { ...pathRef, xd: { CADCRAFT_ARRAY: [[1000, JSON.stringify({ v: 1, kind: 'path', src: '*U1', bx: 0, by: 0, path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, rev: false, method: 'measure', items: 0, sp: 20, align: true })]] } }, 'arr:sp', { x: 35, y: 0 });
  out.arrayGripMove = moves;

  // itemAt: the reference's item 1 is at (0,0), item 2 at (20,0), item 3 at (40,0); row 2 at y=15
  const at = [];
  for (const [label, p] of [
    ['item 1 centre', { x: 0, y: 0 }],
    ['item 2 centre', { x: 20, y: 0 }],
    ['item 2 shifted', { x: 22, y: 1 }],
    ['item 4 (row 2)', { x: 0, y: 15 }],
    ['item 6', { x: 40, y: 15 }],
    ['inside item 2 s box', { x: 28, y: 4 }],
    ['nowhere', { x: 500, y: 500 }],
    ['between items, nearer 2', { x: 19, y: 0 }],
  ]) {
    at.push({ label, pt: p, result: A.itemAt(base, base.all()[0], p) });
  }
  out.itemAt = at;
  out.itemAtSetup = lean(base);

  // replaceItems: the item at index 1 shows the circle, placed on the array's base point
  const reps = [];
  {
    const setup = mkDoc((d) => {
      arrDoc(d, { kind: 'rect', cols: 3, rows: 1, dx: 20, dy: 0, ang: 0 });
      d.add({ type: 'circle', layer: 'R', color: 3, cx: 100, cy: 50, r: 4 });
    });
    const before = lean(setup);
    const ids = setup.all().map((e) => e.id);
    let got;
    setup.change('REP', () => {
      got = A.replaceItems(setup, setup.get(ids[0]), [1], [setup.get(ids[1])], { x: 98, y: 50 });
    });
    reps.push({
      label: 'one item replaced by a circle',
      setup: before,
      target: 0,
      objs: [1],
      base: { x: 98, y: 50 },
      indexes: [1],
      result: stripIds(strip(got)),
      after: lean(setup),
    });
  }
  {
    // every item that showed the old unnamed replacement is replaced, so the old block is dropped
    const d2 = mkDoc((d) => {
      d.defineBlock({ name: '*U7', base: { x: 0, y: 0 }, entities: [{ type: 'line', layer: '0', x1: 0, y1: 0, x2: 2, y2: 0 }] });
      arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 20, dy: 0, ang: 0, rep: { 0: '*U7', 1: '*U7' } });
      d.add({ type: 'circle', layer: 'R', cx: 100, cy: 50, r: 4 });
    });
    const before = lean(d2);
    const ids = d2.all().map((e) => e.id);
    let got;
    d2.change('REP', () => {
      got = A.replaceItems(d2, d2.get(ids[0]), [0, 1], [d2.get(ids[1])], { x: 100, y: 50 });
    });
    reps.push({
      label: 'replacing every item that showed the old replacement drops its block',
      setup: before,
      target: 0,
      objs: [1],
      base: { x: 100, y: 50 },
      indexes: [0, 1],
      result: stripIds(strip(got)),
      after: lean(d2),
    });
  }
  out.replaceItems = reps;
}

// ---------------------------------------------------------------------------
// arrayHook: numbers changed, arrays erased, curve copies and edits (the link pass)
{
  const hook = [];
  const h = (label, setup, op) => {
    const d = mkDoc(setup);
    const before = lean(d);
    let info = null;
    d.change('op', () => {
      const ids = d.all().map((e) => e.id);
      info = op(d, ids);
    });
    hook.push({ label, setup: before, op: op.spec, result: info === undefined ? null : clone(info), after: lean(d), note: d.lastNote ?? null });
  };
  const arrDoc = (doc, a, extra) => {
    const id = doc.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 }).id;
    doc.add({ type: 'line', layer: '0', x1: 0, y1: 5, x2: 10, y2: 5 });
    const e = A.makeArray(doc, [doc.get(id), doc.get(id + 1)], a);
    if (extra && e) extra(doc, e);
    return e;
  };
  const patch = (patch) => {
    const fn = (d, ids) => {
      const id = ids[0];
      const e = d.get(id);
      const a = A.arrayOf(e);
      const nums = { ...a, ...patch };
      d.update(id, A.withArray(e, A.cleanArray(nums)));
    };
    fn.spec = { kind: 'patch', target: 0, patch };
    return fn;
  };
  const remove = (target) => {
    const fn = (d, ids) => { d.remove(ids[target]); };
    fn.spec = { kind: 'remove', target };
    return fn;
  };
  const copyTarget = (target) => {
    const fn = (d, ids) => {
      const e = d.get(ids[target]);
      const c = { ...e };
      delete c.id;
      delete c.key;
      d.add(c);
    };
    fn.spec = { kind: 'copy', target };
    return fn;
  };
  const curveMove = (target, fields) => {
    const fn = (d, ids) => {
      const e = d.get(ids[target]);
      d.update(ids[target], { ...e, ...fields });
    };
    fn.spec = { kind: 'curveMove', target, fields };
    return fn;
  };
  const curveRetype = (target, fields) => {
    const fn = (d, ids) => {
      const e = d.get(ids[target]);
      const n = { ...e, ...fields };
      for (const k of ['x1', 'y1', 'x2', 'y2']) if (!(k in fields)) delete n[k];
      d.update(ids[target], n);
    };
    fn.spec = { kind: 'curveMove', target, fields, clearLine: true };
    return fn;
  };

  // 1. numbers changed: the array block is built again
  h('numbers changed rebuilds the array block',
    (d) => arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 }), patch({ cols: 4 }));
  // 2. array erased: its unnamed blocks go too (nothing else uses them)
  h('array erased removes its unnamed blocks',
    (d) => arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 }), remove(0));
  // 3. array erased while another object still uses its array block: the blocks stay
  h('array erased while its block is still used',
    (d) => arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0 }, (doc, e) => doc.add({ ...e, id: undefined, key: undefined, xd: undefined })),
    remove(0));
  // 4. a replacement that no item shows any more is removed
  h('dropped replacement block is removed',
    (d) => {
      d.defineBlock({ name: '*U7', base: { x: 0, y: 0 }, entities: [{ type: 'circle', layer: '0', cx: 0, cy: 0, r: 2 }] });
      arrDoc(d, { kind: 'rect', cols: 2, rows: 1, dx: 10, dy: 0, ang: 0, rep: { 1: '*U7' } });
    },
    patch({ rep: {} }));

  // a linked path array and its curve (the curve carries the token)
  const linked = (curve) => (d) => {
    const a = A.cleanArray({ kind: 'path', path: { type: 'line', x1: 0, y1: 0, x2: 100, y2: 0 }, rev: false, method: 'divide', items: 3, sp: 0, align: true, link: 'k111', a0: 0 });
    // the source objects first (makeArray removes them), then the curve the array follows
    const id = d.add({ type: 'line', layer: '0', x1: 0, y1: 0, x2: 10, y2: 0 }).id;
    d.add({ type: 'line', layer: '0', x1: 0, y1: 5, x2: 10, y2: 5 });
    A.makeArray(d, [d.get(id), d.get(id + 1)], a);
    const c = { type: 'line', layer: 'P', x1: 0, y1: 0, x2: 100, y2: 0, xd: { CADCRAFT_ALINK: [[1000, 'k111']] } };
    d.add(curve ? { ...c, ...curve } : c);
  };
  // 5. a copy of the array alone loses its link (the curve was not touched in this change)
  h('array copied alone loses its link', linked(), copyTarget(0));
  // 6. the curve moved: the array follows it and its block is built again
  h('curve moved updates the linked array', linked(), curveMove(1, { x1: -10, y1: 5, x2: 90, y2: 15 }));
  // 7. the curve erased: the array keeps its last shape and loses its link
  h('curve erased unlinks the array', linked(), remove(1));
  // 8. the curve changed to a circle: the array follows the new shape
  h('curve changed to a circle updates the linked array', linked(), curveRetype(1, { type: 'circle', cx: 50, cy: 0, r: 10 }));
  // 9. the curve changed to something that is not a curve: the array keeps its shape and says so
  h('curve changed to text unlinks nothing but notes', linked(), curveRetype(1, { type: 'text', x: 0, y: 0, s: 'hi', h: 2 }));
  out.arrayHook = hook;
}

process.stdout.write(JSON.stringify(out, null, 1) + '\n');
