// The Node oracle for the rest of `laser` (laser-model.js jobFor, sValue, rotaryScale, layerOps, setLayerOps, burnOrder,
// moveInOrder, settingsOf, pasteSettings, sentState, turnAllOff, putBack, onlyThis): prints the FNV-1a 64 hash of each case
// the Rust test `laser_rest_matches_the_js_under_node` compares.
//   node tests/asm_laser_rest_oracle.mjs /path/to/js-apps/partcraft/app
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
const clone = (x) => JSON.parse(JSON.stringify(x));
const job = () => ({
  format: 'cadcraft-laser', version: 1, machine: LM.defaultMachine(), origin: 'job',
  layers: [
    { name: 'Cut1', mode: 'cut', power: 100, speed: 300, passes: 1 },
    { name: 'Fill1', mode: 'fill', power: 25, speed: 4000, passes: 1, interval: 0.1, angle: 0, bidirectional: true, overscan: 2, crosshatch: false },
    { name: 'Pic1', mode: 'image', power: 60, speed: 4000, passes: 1, interval: 0.1, angle: 0, bidirectional: true, overscan: 2, dither: 'floyd', threshold: 128, gamma: 1, invert: false, levels: 16, minPower: 0, skipGap: 2 },
    { name: 'Off1', mode: 'off', power: 0, speed: 1000, passes: 1 },
  ],
});
const out = {};
out.jobFor = (() => {
  const j = job();
  const r = LM.jobFor(j, ['Fill1', 'New1', 'Cut1']);
  return { r, origLayers: j.layers.length, r2: LM.jobFor(j, ['Cut1', 'Gone']) };
})();
const sm = (m) => m;
out.sValue = [
  [sm({ sMax: 1000 }), 0], [sm({ sMax: 1000 }), 50], [sm({ sMax: 1000 }), 12.5], [sm({ sMax: 1000 }), 150], [sm({ sMax: 1000 }), -5],
  [sm({ controller: 'smoothie', sMax: 300 }), 50], [sm({ controller: 'marlin', sMax: 255 }), 50], [sm({ controller: 'grbl', sMax: 800 }), 30],
  [sm({ controller: 'bad', sMax: 500 }), 25],
].map(([m, p]) => LM.sValue(m, p));
out.rotary = [
  LM.rotaryScale(null), LM.rotaryScale({}), LM.rotaryScale({ rotary: { kind: 'roller', rollerDia: 30, mmPerTurn: 360, objectDia: 0 } }),
  LM.rotaryScale({ rotary: { kind: 'chuck', rollerDia: 30, mmPerTurn: 360, objectDia: 80 } }), LM.rotaryScale({ rotary: { kind: 'chuck', objectDia: 0, mmPerTurn: 100 } }),
  LM.rotaryCircumference(null), LM.rotaryCircumference({}), LM.rotaryCircumference({ rotary: { objectDia: 80 } }),
  LM.rotaryCircumference({ rotary: { objectDia: 0 } }), LM.rotaryCircumference({ rotary: { objectDia: '80' } }),
];
const layers = [
  { name: 'L1', mode: 'fill', power: 25, more: [{ mode: 'cut', power: 100 }, { mode: 'score', power: 20 }], together: true, extra: 1 },
  { name: 'L2', mode: 'cut', power: 100 },
  { name: 'L3', mode: 'off', power: 0 },
];
out.ops = [
  layers.map((l) => LM.layerOps(l)),
  LM.setLayerOps({ name: 'X', mode: 'fill', power: 25, together: true }, [{ mode: 'cut', power: 90 }, { mode: 'score' }, { mode: 'engrave' }]),
  LM.setLayerOps({ name: 'Y', mode: 'cut', power: 100 }, [{ mode: 'cut', power: 50 }]),
];
out.order = (() => {
  const j = job();
  const j2 = clone(j); j2.order = ['Pic1', 'Cut1'];
  const j3 = clone(j); j3.order = ['Z', 'Fill1', 'Fill1']; j3.layers.push({ name: 'Eng', mode: 'engrave', power: 30 }, { name: 'Scr', mode: 'score', power: 20 }, { name: 'Off2', mode: 'off' });
  const shown = LM.burnOrder(j2);
  return {
    b0: LM.burnOrder(j), b2: LM.burnOrder(j2), b3: LM.burnOrder(j3), shown,
    m1: LM.moveInOrder(j2, shown, 'Cut1', 0), m2: LM.moveInOrder(j2, shown, 'Cut1', 9), m3: LM.moveInOrder(j2, shown, 'New', 1), m4: LM.moveInOrder(j2, shown, 'Pic1', -3),
    j2, j3,
  };
})();
out.settings = [
  LM.settingsOf(null), LM.settingsOf({ name: 'Off1', mode: 'off' }), LM.settingsOf(layers[0]), LM.settingsOf({ name: 'A', mode: 'cut', power: 100, speed: 300 }),
];
out.paste = (() => {
  const j = job();
  j.layers.push({ name: 'Fill2', mode: 'fill', power: 10, speed: 100, passes: 1, interval: 0.3, angle: 0, bidirectional: true, overscan: 1, crosshatch: false });
  const copyFill = { mode: 'fill', power: 40, speed: 1000, passes: 2, interval: 0.2, angle: 45, bidirectional: false, overscan: 3, crosshatch: true, zOffset: 2 };
  const copyCut = { mode: 'cut', power: 80, speed: 200, passes: 1, kerf: 0.2 };
  const copyPic = { mode: 'image', power: 70, speed: 5000, passes: 1, interval: 0.05, angle: 0, bidirectional: true, overscan: 1, more: [{ mode: 'cut' }], mask: { layer: 'Pic1', side: 'inside', feather: 0 } };
  const r1 = LM.pasteSettings(j, copyFill, ['Cut1', 'Fill2', 'Pic1', 'Off1']);
  const j2 = job(); const r2 = LM.pasteSettings(j2, copyPic, ['Pic1', 'Cut1', 'Fill1']);
  const j3 = job(); const r3 = LM.pasteSettings(j3, copyCut, ['Pic1', 'Fill1', 'Cut1']);
  const j4 = job(); const r4 = LM.pasteSettings(j4, null, ['Cut1']);
  return { r1, j, r2, j2, r3, j3, r4, j4 };
})();
out.sent = [LM.sentState({ layers: [] }), LM.sentState({ layers: [{ mode: 'off' }] }), LM.sentState({ layers: [{ mode: 'cut' }, { mode: 'off' }] }), LM.sentState({ layers: [{ mode: 'cut' }, { mode: 'fill' }] })];
out.allOff = (() => {
  const j = job();
  const mem = LM.turnAllOff(j);
  const j2 = job();
  const mem2 = LM.turnAllOff(j2);
  const n1 = LM.putBack(j2, mem2, false);
  const j3 = job(); LM.turnAllOff(j3);
  const n2 = LM.putBack(j3, null, false);
  const j4 = job(); LM.turnAllOff(j4);
  const n3 = LM.putBack(j4, { Fill1: { name: 'Fill1', mode: 'off', power: 0 } }, false);
  const j5 = job(); LM.turnAllOff(j5);
  const n4 = LM.putBack(j5, undefined, true);
  return { j, mem, j2, n1, j3, n2, j4, n3, j5, n4 };
})();
out.onlyThis = (() => {
  const j = job();
  const mem1 = LM.onlyThis(j, 'Fill1', null);
  const j2 = job();
  const mem2 = LM.onlyThis(j2, 'Fill1', null);
  const mem3 = LM.onlyThis(j2, 'Cut1', mem2);
  const j3 = job();
  const mem4 = LM.onlyThis(j3, 'Off1', null);
  const j4 = job();
  const mem5 = LM.onlyThis(j4, 'Off1', { Off1: { name: 'Off1', mode: 'cut', power: 100, speed: 300, passes: 1, zz: 9 } });
  const j5 = job();
  const mem6 = LM.onlyThis(j5, 'New1', {});
  return { j, mem1, j2, mem2, mem3, j3, mem4, j4, mem5, j5, mem6 };
})();
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
