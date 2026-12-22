// The Node oracle for `viewcube` (viewcube.js basis / slerpView / viewAngle) and named-views `blendFrame`:
// prints the FNV-1a 64 hash of each case the Rust test `viewcube_and_blend_frame_match_the_js_under_node` compares.
//   node tests/asm_viewcube_oracle.mjs /path/to/js-apps/partcraft/app
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const VC = await import(new URL('viewcube.js', appDir).href);
const NV = await import(new URL('named-views.js', appDir).href);

const hash = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const F = (dir, up) => ({ dir, up });
const frames = [
  F([1, 0, 0], [0, 0, 1]),
  F([0, 0, 1], [0, 1, 0]),
  F([0, 0, 1], [0, 0, 1]),          // up along the line of sight: basis fallback
  F([0, 1, 0], [0, 0, 1]),
  F([1, 1, 1], [0, 0, 1]),
  F([-1, 0, 0], [0, 0, 1]),         // opposite turn (c < 0)
  F([0.7071067811865476, 0, 0.7071067811865476], [0, 1, 0]),
];
const out = {};
out.basis = frames.map((f) => VC.basis(f));
out.slerp = [
  VC.slerpView(frames[0], frames[1], -0.5),
  VC.slerpView(frames[0], frames[1], 0),
  VC.slerpView(frames[0], frames[1], 0.25),
  VC.slerpView(frames[0], frames[1], 0.5),
  VC.slerpView(frames[0], frames[1], 1),
  VC.slerpView(frames[0], frames[1], 1.5),
  VC.slerpView(frames[2], frames[4], 0.5),
  VC.slerpView(frames[5], frames[0], 0.5),
  VC.slerpView(frames[6], frames[6], 0.3),
  VC.slerpView(frames[0], frames[0], 0.5),
  VC.slerpView(frames[1], frames[6], 0.75),
];
out.angle = [
  VC.viewAngle(frames[0], frames[1]),
  VC.viewAngle(frames[0], frames[5]),
  VC.viewAngle(frames[0], frames[0]),
  VC.viewAngle(frames[2], frames[4]),
];
const cam = (eye, target, up, half) => ({ eye, target, up, half });
const A = { dir: [1, 0, 0], up: [0, 0, 1], target: [0, 0, 0], half: 50 };
const B = { dir: [0, 1, 0], up: [0, 1, 0], target: [10, -20, 30], half: 20 };
out.blend = [
  NV.blendFrame(A, B, -0.5),
  NV.blendFrame(A, B, 0),
  NV.blendFrame(A, B, 0.25),
  NV.blendFrame(A, B, 0.5),
  NV.blendFrame(A, B, 0.75),
  NV.blendFrame(A, B, 1),
  NV.blendFrame(A, B, 2),
  NV.blendFrame({ dir: [0, 0, 1], up: [0, 0, 1], target: [1, 2, 3], half: 10 }, { dir: [-1, 0, 0], up: [0, 0, 1], target: [4, 5, 6], half: 10 }, 0.5),
];
out.camFrameRound = [cam([10, 20, 30], [0, 0, 0], [0, 0, 1], 50), cam([0, 0, 0], [0, 1, 0], [0, 0, 1], 20), cam([3, 4, 5], [-1, -2, -3], [1, 0, 0], 7)].map((c) => NV.camFrame(c));
for (const [k, v] of Object.entries(out)) console.log(k, hash(JSON.stringify(v)));
