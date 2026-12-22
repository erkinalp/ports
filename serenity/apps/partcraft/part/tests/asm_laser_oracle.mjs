// The Node oracle for `laser` (laser/laser-model.js constants, newLayer, defaultMachine, cleanJob): prints the FNV-1a 64
// hash of each case the Rust test `laser_jobs_match_the_js_under_node` compares.
//   node tests/asm_laser_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const LM = await import(new URL('laser/laser-model.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const out = {};
out.consts = {
  FORMAT: LM.FORMAT, VERSION: LM.VERSION, MODES: LM.MODES, ORDER: LM.ORDER, MAX_MORE: LM.MAX_MORE, MORE_MODES: LM.MORE_MODES,
  KERF_SIDES: LM.KERF_SIDES, TAB_LENGTH: LM.TAB_LENGTH, LEADS: LM.LEADS, DIRS: LM.DIRS, DITHER_NAMES: LM.DITHER_NAMES, DEFAULTS: LM.DEFAULTS,
};
out.newLayer = [LM.newLayer('L', 'cut'), LM.newLayer('X', 'bad'), LM.newLayer('I', 'image'), LM.newLayer('T')];
out.defaultMachine = LM.defaultMachine();
out.basic = [
  LM.cleanJob(null), LM.cleanJob(undefined), LM.cleanJob({}), LM.cleanJob({ machine: null, layers: 'x' }),
  LM.cleanJob({ origin: 'drawing', machine: {}, layers: [{ name: 'Cut1', mode: 'cut' }, { name: '', mode: 'cut' }, null, { name: 'Cut1', mode: 'fill' }, 'x'] }),
];
out.machine = [
  LM.cleanJob({ machine: { zAxis: true, zFeed: '500', zMin: -100, zMax: 200 } }).machine,
  LM.cleanJob({ machine: { zAxis: false, zFeed: 500 } }).machine,
  LM.cleanJob({ machine: { kind: 'plasma', touchOff: { on: true, distance: 25 }, travelZ: 10, pierceTime: '1.5' } }).machine,
  LM.cleanJob({ machine: { controller: 'marlin', sMax: undefined } }).machine,
  LM.cleanJob({ machine: { controller: 'marlin' } }).machine,
  LM.cleanJob({ machine: { controller: 'smoothie', sMax: '' } }).machine,
  LM.cleanJob({ machine: { controller: 'plain', sMax: 300 } }).machine,
  LM.cleanJob({ machine: { controller: 'grbl', sMax: 500 } }).machine,
  LM.cleanJob({ machine: { controller: 'bad' } }).machine,
  LM.cleanJob({ machine: { startLines: 'G21\nG90 \u0001X', endLines: 'M5\n\nG0 X0' } }).machine,
  LM.cleanJob({ machine: { startLines: '  \n ' } }).machine,
  LM.cleanJob({ machine: { rotary: { kind: 'chuck', axis: 'x', mmPerTurn: 120, objectDia: 40 } } }).machine,
  LM.cleanJob({ machine: { rotary: { kind: 'roller', axis: 'q', rollerDia: '50' }, kind: 'plasma', controller: 'marlin' } }).machine,
  LM.cleanJob({ machine: { kind: 'plasma', rotary: { kind: 'chuck' }, controller: 'marlin', startLines: 'x' } }).machine,
  LM.cleanJob({ machine: { dynamic: false, air: true, setLaserMode: false, framePower: '40', tol: 0.5, sMax: 2500.6, rapid: 200, bedW: 300, bedH: 200 } }).machine,
];
const layer = (extra) => ({ machine: {}, layers: [{ name: 'L', ...extra }] });
out.layers = [
  LM.cleanJob(layer({ mode: 'cut', power: '80', speed: '400', passes: 2.6 })),
  LM.cleanJob(layer({ mode: 'cut', kerf: 0.2, kerfSide: 'inside', tabs: { count: 3, length: 2 }, leadIn: { kind: 'line', length: 2 }, leadOut: { kind: 'arc', length: 0 }, pierce: 1.5, overcut: 2, perf: { cut: 5, skip: 0 } })),
  LM.cleanJob(layer({ mode: 'cut', kerf: 0, kerfSide: 'auto', tabs: { count: 0, length: 0.5 }, leadIn: { kind: 'none', length: 5 }, pierce: 0, perf: { cut: 0, skip: 0 } })),
  LM.cleanJob(layer({ mode: 'score', leadIn: { kind: 'line', length: 5 }, leadOut: { kind: 'bad', length: 5 }, overcut: 1 })),
  LM.cleanJob(layer({ mode: 'engrave', power: 50 })),
  LM.cleanJob(layer({ mode: 'fill', interval: 0.2, angle: 45, bidirectional: false, overscan: 5, crosshatch: true })),
  LM.cleanJob(layer({ mode: 'offsetfill', interval: 0.05, angle: 45 })),
  LM.cleanJob(layer({ mode: 'image', dither: 'halftone', lpi: 80, screenAngle: 30, spot: 'line', threshold: 100, gamma: 2, invert: true, levels: 8, minPower: 5, skipGap: 3, overscan: 4, interval: 0.05, angle: 15, bidirectional: false })),
  LM.cleanJob(layer({ mode: 'image', dither: 'newsprint', lpi: 100, spot: 'diamond' })),
  LM.cleanJob(layer({ mode: 'image', dither: 'floyd', lpi: 10, spot: 'x' })),
  LM.cleanJob(layer({ mode: 'image', mask: { layer: 'M', side: 'outside', feather: 2 }, depth: { steps: 3.4, deep: 'light', power0: 10, power1: 20, pause: 5 } })),
  LM.cleanJob(layer({ mode: 'image', mask: { layer: '', side: 'outside' }, depth: { steps: 1 } })),
  LM.cleanJob(layer({ mode: 'fill', zOffset: 2, zStep: 1.5 })),
  LM.cleanJob(layer({ mode: 'fill', zOffset: 0, zStep: 0 })),
  LM.cleanJob(layer({ mode: 'off', power: 100, speed: 5, passes: 9 })),
  LM.cleanJob(layer({ mode: 'bad', power: 100 })),
  LM.cleanJob(layer({ mode: 'fill', more: [{ mode: 'cut', power: 90 }, { mode: 'image' }, { mode: 'score' }, { mode: 'engrave' }, { mode: 'fill' }] })),
  LM.cleanJob(layer({ mode: 'fill', together: true, more: [{ mode: 'cut' }, { mode: 'bad' }, null] })),
  LM.cleanJob(layer({ mode: 'fill', together: false, more: [{ mode: 'bad' }] })),
  LM.cleanJob(layer({ mode: 'image', more: [{ mode: 'cut' }] })),
  LM.cleanJob(layer({ mode: 'off', more: [{ mode: 'cut' }] })),
  LM.cleanJob({ layers: Array.from({ length: 3 }, (_, n) => ({ name: 'L' + n, mode: 'fill' })) }),
];
const at = (extra) => LM.cleanJob({ machine: {}, layers: [], ...extra });
out.extras = [
  at({ starts: [{ layer: 'A', at: [1, 2] }, { layer: 'B', at: ['3', '4'], dir: 'cw' }, { layer: '', at: [1, 2] }, { layer: 'C', at: [true, 2] }, { layer: 'D', at: [1] }, { layer: 'E', at: [1e10, 0] }, { layer: 'F', at: [5, true], free: true, dir: 'bad' }, null] }),
  at({ tabAt: [{ layer: 'A', at: [1, 2] }, { layer: 'A', at: ['1', 2] }, { layer: '', at: [1, 2] }, { layer: 'B', at: [3, 4], off: true }] }),
  at({ order: ['A', 'B', 'A', 5, 'C', 'C'] }), at({ order: [5, null] }), at({ order: 'x' }),
  at({ place: { dx: 1, dy: 2, turn: 90 } }), at({ place: { dx: 0, dy: 0, turn: 0 } }),
  at({ register: { a1: [0, 0], a2: [100, 0], scale: true } }), at({ register: { a1: [0, 0], a2: [100] } }), at({ register: { a1: [0, 0], a2: [100, 'x'] } }),
  at({ origin: 'drawing' }), at({ origin: 'other' }),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
