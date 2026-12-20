// The Node oracle for `nest` geometry (flatten, loopArea, regionArea) and `nest_stock` (newStock, stockId, cleanStock):
// prints the FNV-1a 64 hash of each case the Rust test `stock_matches_the_js_under_node` compares.
//   node tests/asm_stock_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const N = await import(new URL('nest/nest.js', appDir).href);
const NS = await import(new URL('nest/nest-stock.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const square = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 0, y: 10 }];
const sq2 = [{ x: 4, y: 4 }, { x: 6, y: 4 }, { x: 6, y: 6 }, { x: 4, y: 6 }];
const arcLoop = [{ x: 0, y: 0, b: 1 }, { x: 10, y: 0, b: 1 }];
const mixed = [{ x: 0, y: 0, b: 0.5 }, { x: 10, y: 0 }, { x: 10, y: 10, b: -0.3 }, { x: 0, y: 10 }];
const tri = [{ x: 1, y: 2 }, { x: 5, y: 2 }, { x: 1, y: 6 }];
const outset = [{ x: 3, y: 4 }, { x: 13, y: 4 }, { x: 13, y: 14 }, { x: 3, y: 14 }];
const out = {};
out.consts = { STOCK_FORMAT: NS.STOCK_FORMAT, STOCK_VERSION: NS.STOCK_VERSION, STATUSES: NS.STATUSES, newStock: NS.newStock(), ids: [0, 1, 7, 42, 999, 12345].map(NS.stockId) };
out.flatten = [
  N.flatten(square), N.flatten(square, 0.5), N.flatten(arcLoop), N.flatten(arcLoop, 0.01), N.flatten(mixed, 0.2), N.flatten(tri),
  N.flatten([{ x: 0, y: 0, b: 1 }]), N.flatten([]), N.flatten([{ x: 0, y: 0, b: 1 }, { x: 0, y: 0, b: 1 }]),
];
out.areas = [
  N.loopArea(square), N.loopArea(arcLoop), N.loopArea(mixed), N.loopArea(tri), N.loopArea(sq2),
  N.regionArea([square]), N.regionArea([square, sq2]), N.regionArea([arcLoop, sq2]), N.regionArea([mixed, tri]),
];
const item = (extra) => ({
  number: 7, material: 'Ply', thickness: 18, loops: [square], created: '2026-12-07', source: { job: 'Job 1', sheet: 2 }, status: 'available', usedIn: 'Bin', note: 'n', ...extra,
});
const mk = (extra) => ({ format: 'cadcraft-stock', version: 1, next: 1, items: [item()], ...extra });
out.stock = [
  NS.cleanStock(null), NS.cleanStock(undefined), NS.cleanStock({}), NS.cleanStock({ format: 'other', items: [item()] }), NS.cleanStock([]),
  NS.cleanStock(mk({})),
  NS.cleanStock(mk({ items: [item({ number: '8', material: 'a\u0001b\u007f c', thickness: '2.5', usedIn: 'u'.repeat(100), note: 'n'.repeat(250), created: 'bad', status: 'scrap', source: { job: 'j', sheet: '3.9', parent: 5 } })] })),
  NS.cleanStock(mk({ items: [item({ number: 1.5 }), item({ number: 2, loops: [] }), item({ number: 2, loops: null }), item({ number: 2, loops: [[{ x: 0, y: 0 }, { x: 1, y: 0 }]] }), item({ number: 2, loops: [[{ x: 'a', y: 0 }, { x: 1, y: 0 }, { x: 1, y: 1 }]] }), item({ number: 2, loops: [[{ x: 0, y: 0, b: 'x' }, { x: 1, y: 0 }, { x: 1, y: 1 }]] }),
    item({ number: 2, loops: [[{ x: 0, y: 0, b: 5000 }, { x: 1, y: 0 }, { x: 1, y: 1 }]] }), item({ number: 3, loops: [null] }), item({ number: 4, loops: [tri] }), item({ number: 4, loops: [square] })] })),
  NS.cleanStock(mk({ items: [item({ number: 9, loops: [outset], source: null, status: 'bad', thickness: null, created: '2026-12-07T10:00:00Z' })] })),
  NS.cleanStock(mk({ items: [item({ number: 11, loops: [square, sq2], source: { job: 'J', sheet: -2, parent: 2.5 }, status: 'used', thickness: 0 })] })),
  NS.cleanStock(mk({ items: [item({ number: 12, loops: [[{ x: 0, y: 0, b: '0.5' }, { x: 10, y: 0 }, { x: 10, y: 10 }]], source: { job: 'J', sheet: 0, parent: 0 } })] })),
  NS.cleanStock(mk({ items: [item({ number: 13, loops: [mixed, tri] }), item({ number: 13, loops: [square] }), item({ number: 14, loops: [square] })] })),
  NS.cleanStock(mk({ next: 100 })),
  NS.cleanStock(mk({ next: '5.9', items: [item({ number: 7 }), item({ number: 9 })] })),
  NS.cleanStock(mk({ next: 1, items: [item({ number: 7 }), item({ number: 3 })] })),
  NS.cleanStock(mk({ items: [item({ loops: [square, null, tri] })] })),
  NS.cleanStock(mk({ items: [item({ number: 20, thickness: 1e5 }), item({ number: 21, thickness: -1 }), item({ number: 22, thickness: true })] })),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
