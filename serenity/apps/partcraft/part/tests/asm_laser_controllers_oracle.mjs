// The Node oracle for `laser_controllers` (laser/laser-controllers.js CONTROLLERS, FORMS, formOf, isGrbl, sRange,
// powerWord, topPower, canDo, cleanLines): prints the FNV-1a 64 hash of each case the Rust test
// `laser_controllers_match_the_js_under_node` compares.
//   node tests/asm_laser_controllers_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const C = await import(new URL('laser/laser-controllers.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const M = (m) => m;
const out = {};
out.consts = { CONTROLLERS: C.CONTROLLERS, FORMS: C.FORMS };
out.formOf = [C.formOf(null), C.formOf(undefined), C.formOf({}), C.formOf({ controller: 'grbl' }), C.formOf({ controller: 'marlin' }), C.formOf({ controller: 'smoothie' }), C.formOf({ controller: 'plain' }), C.formOf({ controller: 'bad' })];
out.isGrbl = [C.isGrbl(null), C.isGrbl({}), C.isGrbl({ controller: 'grbl' }), C.isGrbl({ controller: 'marlin' }), C.isGrbl({ controller: 'smoothie' }), C.isGrbl({ controller: 'plain' })];
out.sRange = [C.sRange(M({ sMax: 1000 })), C.sRange(M({ controller: 'marlin', sMax: 255 })), C.sRange(M({ controller: 'smoothie', sMax: 300 })), C.sRange(M({ controller: 'plain', sMax: 255 })), C.sRange(M({ controller: 'bad', sMax: 500 }))];
out.powerWord = [
  C.powerWord(M({ controller: 'grbl', sMax: 1000 }), 1000), C.powerWord(M({ controller: 'grbl', sMax: 1000 }), 250), C.powerWord(M({ controller: 'grbl', sMax: 1000 }), 0),
  C.powerWord(M({ controller: 'grbl', sMax: 1000 }), 5), C.powerWord(M({ controller: 'grbl', sMax: 1000 }), 1234), C.powerWord(M({ controller: 'marlin', sMax: 255 }), 128),
  C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 1000), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 500), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 0),
  C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 1), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 999), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 3),
  C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 5), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 4), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 1234),
  C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 1250), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), -500), C.powerWord(M({ controller: 'smoothie', sMax: 300 }), -0.4),
  C.powerWord(M({ controller: 'smoothie', sMax: 300 }), 0.4), C.powerWord(M({ controller: 'plain', sMax: 250 }), 7),
];
out.topPower = [C.topPower(M({ controller: 'grbl', sMax: 1000 })), C.topPower(M({ controller: 'marlin', sMax: 255 })), C.topPower(M({ controller: 'smoothie', sMax: 300 })), C.topPower(M({ controller: 'plain', sMax: 250 })), C.topPower(M({ controller: 'grbl', sMax: 0 }))];
out.canDo = [];
for (const ctl of ['grbl', 'marlin', 'smoothie', 'plain']) for (const f of ['dynamic', 'lasermode', 'frame', 'other']) out.canDo.push(C.canDo(M({ controller: ctl }), f));
out.cleanLines = [
  C.cleanLines('G21\nG90'), C.cleanLines('G21\r\nG90\r\n'), C.cleanLines('  G0 X0\tY0  '), C.cleanLines('a\u0001b\u007fc\u00e9d'),
  C.cleanLines('x'.repeat(80)), C.cleanLines(Array.from({ length: 12 }, (_, i) => 'L' + i).join('\n')), C.cleanLines('  \n \n'), C.cleanLines(null), C.cleanLines(5), C.cleanLines(''),
];
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
