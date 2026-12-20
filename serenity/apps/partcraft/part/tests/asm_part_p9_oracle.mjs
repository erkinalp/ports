// The Node oracle for dome.js, knurl.js, scaleface.js, corner-relief.js and defeature-model.js (0.13–0.14 features):
// prints the FNV-1a 64 hash of the JSON of each case the Rust test `p9_feature_readers_match_the_js_under_node` compares.
//   node tests/asm_part_p9_oracle.mjs /path/to/js-apps/partcraft/app
import { register } from 'node:module';
import { readFileSync } from 'node:fs';
const appArg = process.argv[2] || new URL('../../../../../../../js-apps/partcraft/app/', import.meta.url).pathname;
const appDir = new URL(appArg.endsWith('/') ? appArg : appArg + '/', 'file:///');
const loader = [
  'export async function resolve(specifier, context, next) {',
  '  try { return await next(specifier, context); }',
  '  catch (e) {',
  "    if ((specifier.startsWith('./') || specifier.startsWith('../')) && specifier.includes('addons/')) {",
  "      return { url: 'data:text/javascript,export const readAddonBodies=()=>null;export const readAddonData=()=>null;export default {};', shortCircuit: true };",
  '    }',
  '    throw e;',
  '  }',
  '}',
].join('\n');
register('data:text/javascript,' + encodeURIComponent(loader));
const I18N = await import(new URL('i18n.js', appDir).href);
I18N.init({ locale: 'en', strings: JSON.parse(readFileSync(new URL('lang/en.json', appDir), 'utf8')) });
const P = await import(new URL('part.js', appDir).href);
const S = await import(new URL('sketch.js', appDir).href);
const D = await import(new URL('dome.js', appDir).href);
const K = await import(new URL('knurl.js', appDir).href);
const SF = await import(new URL('scaleface.js', appDir).href);
const CR = await import(new URL('corner-relief.js', appDir).href);
const DF = await import(new URL('defeature-model.js', appDir).href);

const fnv = (s) => {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(s, 'utf8')) {
    h ^= BigInt(b);
    h = BigInt.asUintN(64, h * 0x100000001b3n);
  }
  return h.toString(16).padStart(16, '0');
};
const clone = (x) => JSON.parse(JSON.stringify(x));
const out = {};
const sk = () => ({ id: 'f1', type: 'sketch', name: 'Sketch1', plane: { kind: 'base', name: 'front' }, sketch: S.newSketch() });
const F = 'f1.face:top';

out.consts = {
  DOME_SHAPES: D.DOME_SHAPES, KNURL_STYLES: K.KNURL_STYLES, SCALEFACE_MODES: SF.SCALEFACE_MODES, SCALEFACE_AXES: SF.SCALEFACE_AXES,
  RELIEF_STYLES: CR.RELIEF_STYLES, RELIEF_SIDES: CR.RELIEF_SIDES, DEFEATURE_KINDS: DF.DEFEATURE_KINDS,
  BASE: [D.DOME_BASE, K.KNURL_BASE, SF.SCALEFACE_BASE, CR.RELIEF_BASE, DF.DEFEATURE_BASE],
  ICONS: [D.DOME_ICONS, K.KNURL_ICONS, SF.SCALEFACE_ICONS ?? null, CR.RELIEF_ICONS, DF.DEFEATURE_ICONS],
  DEFAULTS: [D.DOME_DEFAULTS.dome(), K.KNURL_DEFAULTS.knurl(), SF.SCALEFACE_DEFAULTS.scaleface(), CR.RELIEF_DEFAULTS.cornerrelief(), DF.DEFEATURE_DEFAULTS.defeature()],
  LABELS: [P.FEATURE_LABELS.dome, P.FEATURE_LABELS.knurl, P.FEATURE_LABELS.scaleface, P.FEATURE_LABELS.cornerrelief, P.FEATURE_LABELS.defeature],
};

out.dome = {
  problems: [D.domeProblem({ shape: 'round', height: 3, crown: 0 }),
    D.domeProblem({ shape: 'flat', height: 3, crown: 0.5 }), D.domeProblem({ shape: 'flat', height: 3, crown: 0.9 }),
    D.domeProblem({ shape: 'flat', height: 3, crown: 0.91 }), D.domeProblem({ shape: 'flat', height: 3, crown: null }),
    D.domeProblem({ shape: 'cone', height: 3 }), D.domeProblem({ shape: 'round', height: 0 }), D.domeProblem({ shape: 'round', height: 100001 }),
    D.domeProblem({ shape: 'round', height: -1e5 }), D.domeProblem({ shape: 'round', height: '3' }), D.domeProblem({ shape: 'round', height: 3, crown: -0.1 })],
  profile: [0, 0.25, 0.5, 0.75, 1, -1, 2].map((s) => D.domeProfile(s)),
  share: [['round', 0.5, 0.5], ['flat', 0.5, 0.5], ['flat', 0, 0.25], ['flat', null, 0.25], ['round', undefined, 1], ['flat', 0.9, 0.5]].map(([sh, cr, tt]) => D.domeShare(sh, cr, tt)),
  read: [
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F, at: [1, 2, 3] }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F }], height: -2, shape: 'flat', crown: 0.5 },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F, at: [8e8, 8e8, 0] }], height: 5, shape: 'round', crown: null },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F, at: [1e9 + 1, 0, 0] }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F, at: [1, 2] }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F, at: null }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: 'x' }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: 'f9.face:top' }], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [null], height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: 'x', height: 5, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F }], height: 0, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F }], height: 200000, shape: 'round' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F }], height: 5, shape: 'cone' },
    { id: 'f2', type: 'dome', name: 'Dome1', faces: [{ name: F }], height: 5, shape: 'flat', crown: 1 },
  ],
};
out.knurl = {
  problems: [K.knurlProblem({ style: 'straight', pitch: 1, depth: 0.4 }),
    K.knurlProblem({ style: 'diamond', pitch: 1, depth: 0.4, helix: 30, chamfer: 0.2 }),
    K.knurlProblem({ style: 'diamond', pitch: 1, depth: 0.4, helix: 5, chamfer: 0 }),
    K.knurlProblem({ style: 'diamond', pitch: 1, depth: 0.4, helix: 75.1 }),
    K.knurlProblem({ style: 'diamond', pitch: 1, depth: 0.4, helix: null }),
    K.knurlProblem({ style: 'spiral', pitch: 1, depth: 0.4 }), K.knurlProblem({ style: 'straight', pitch: 1e-4, depth: 0.4 }),
    K.knurlProblem({ style: 'straight', pitch: 1, depth: 1e-5 }), K.knurlProblem({ style: 'straight', pitch: 1, depth: 0.4, chamfer: -1 }),
    K.knurlProblem({ style: 'straight', pitch: 1001, depth: 0.4 }), K.knurlProblem({ style: 'straight', pitch: 1, depth: 1001 })],
  grooves: [[10, 1], [10, 2], [3, 10], [20, 0.5], [12.7, 1.27]].map(([d, p]) => K.grooveCount(d, p)),
  read: [
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'straight', pitch: 2, depth: 0.5 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F, at: [1, 2, 3] }], style: 'diamond', pitch: 1.5, depth: 0.3, helix: 40, chamfer: 1 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'diamond', pitch: 1, depth: 0.4, helix: 90 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'straight', pitch: 1, depth: 0.4, helix: 90, chamfer: null },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'spiral', pitch: 1, depth: 0.4 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'straight', pitch: 0, depth: 0.4 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'straight', pitch: 1, depth: 0 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F }], style: 'straight', pitch: 1, depth: 0.4, chamfer: -1 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: F, at: [1, 2] }], style: 'straight', pitch: 1, depth: 0.4 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: [{ name: 'x' }], style: 'straight', pitch: 1, depth: 0.4 },
    { id: 'f2', type: 'knurl', name: 'Knurl1', faces: 'x', style: 'straight', pitch: 1, depth: 0.4 },
  ],
};
out.scaleface = {
  problems: [SF.scalefaceProblem({ mode: 'uniform', factor: 0.5 }),
    SF.scalefaceProblem({ mode: 'one', factor: 0.5, factor2: 0.8, dir: 'x' }),
    SF.scalefaceProblem({ mode: 'one', factor: 0.5, dir: [1, 2, 0] }),
    SF.scalefaceProblem({ mode: 'one', factor: 0.5, factor2: 0, dir: 'x' }),
    SF.scalefaceProblem({ mode: 'one', factor: 0.5, dir: 'q' }),
    SF.scalefaceProblem({ mode: 'one', factor: 0.5, dir: [0, 0, 0] }),
    SF.scalefaceProblem({ mode: 'uniform', factor: 0, about: [1, 2, 3] }),
    SF.scalefaceProblem({ mode: 'uniform', factor: 10001 }),
    SF.scalefaceProblem({ mode: 'uniform', factor: 0.5, about: [1, 2] }),
    SF.scalefaceProblem({ mode: 'uniform', factor: 0.5, about: null }),
    SF.scalefaceProblem({ mode: 'both', factor: 0.5 }),
    SF.scalefaceProblem({ mode: 'uniform', factor: 0.5, about: [1e9 + 1, 0, 0] })],
  read: [
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'uniform', factor: 0.5 },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F, at: [1, 2, 3] }], mode: 'one', factor: 0.8, factor2: 0.9, dir: [1, 2, 0], about: [1, 2, 3] },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'one', factor: 0.8, dir: 'z', about: [0, 0, 0] },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'uniform', factor: 0.5, about: null },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'uniform', factor: 0.5, dir: null },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }, { name: F }], mode: 'uniform', factor: 0.5 },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'one', factor: 0.8, factor2: 0, dir: 'x' },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'one', factor: 0.8, dir: 'q' },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F, at: [1e9 + 1, 0, 0] }], mode: 'uniform', factor: 0.5 },
    { id: 'f2', type: 'scaleface', name: 'ScaleFace1', faces: [{ name: F }], mode: 'uniform', factor: 0.5, about: [1, 2] },
  ],
};
out.relief = {
  problems: [CR.reliefProblem({ dia: 6, style: 'dogbone', side: 'long', clearance: 0 }),
    CR.reliefProblem({ dia: 6, style: 'tbone', side: 'short', clearance: 2.9 }),
    CR.reliefProblem({ dia: 6, style: 'tbone', side: 'short', clearance: 3 }),
    CR.reliefProblem({ dia: 0, style: 'dogbone', side: 'long', clearance: 0 }),
    CR.reliefProblem({ dia: 1001, style: 'dogbone', side: 'long', clearance: 0 }),
    CR.reliefProblem({ dia: 6, style: 'bowtie', side: 'long', clearance: 0 }),
    CR.reliefProblem({ dia: 6, style: 'dogbone', side: 'wide', clearance: 0 }),
    CR.reliefProblem({ dia: 6, style: 'dogbone', side: 'long', clearance: -1 }),
    CR.reliefProblem({ dia: '6', style: 'dogbone', side: 'long', clearance: 0 })],
  deps: [CR.reliefDeps({ type: 'cornerrelief', from: 'f2' }), CR.reliefDeps({ type: 'cornerrelief', from: null }), CR.reliefDeps({ type: 'dome', from: 'f2' })],
  tools: [
    CR.toolDiameters({ studies: { manufacture: { tools: [{ d: 6, kind: 'flat' }, { d: 3, kind: 'drill' }, { d: 6, kind: 'ball' }, { d: 4, kind: 'face' }, { d: 2, kind: 'chamfer' }, { d: 0.5 }, { d: 0 }, { d: '5' }] } } }, []),
    CR.toolDiameters({}, [{ d: 8 }, { d: 5 }, { d: 8 }, { kind: 'drill', d: 1 }]),
    CR.toolDiameters({ studies: { manufacture: { tools: [] } } }, [{ d: 4 }]),
    CR.toolDiameters(null, []),
  ],
  uses: [
    CR.usesCornerRelief({ features: [{ type: 'cornerrelief' }] }),
    CR.usesCornerRelief({ features: [{ type: 'dome' }] }),
    CR.usesCornerRelief({ features: [], studies: { manufacture: { ops: [{ params: { reliefs: 'dogbone' } }] } } }),
    CR.usesCornerRelief({ features: [], studies: { manufacture: { ops: [{ params: { reliefs: 'tbone' } }] } } }),
    CR.usesCornerRelief({ features: [], studies: { manufacture: { ops: [{ params: { reliefs: 'none' } }] } } }),
    D.usesDome({ features: [{ type: 'dome' }] }), D.usesDome({ features: [] }),
    K.usesKnurl({ features: [{ type: 'knurl' }] }), K.usesKnurl({ features: [] }),
    SF.usesScaleface({ features: [{ type: 'scaleface' }] }), SF.usesScaleface({ features: [] }),
    DF.usesDefeature({ features: [{ type: 'defeature' }] }), DF.usesDefeature({ features: [] }),
  ],
  read: [
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: null, dia: 6, style: 'dogbone', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F, at: [1, 2, 3] }], from: 'f1', dia: 8, style: 'tbone', side: 'short', clearance: 1 },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F, at: [8e8, 8e8, 0] }], from: undefined, dia: 8, style: 'tbone', side: 'short', clearance: 1 },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: 'f9', dia: 6, style: 'dogbone', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: 5, dia: 6, style: 'dogbone', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: null, dia: 6, style: 'dogbone', side: 'long', clearance: 3 },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: null, dia: 6, style: 'dogbone', side: 'long', clearance: -1 },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: null, dia: 6, style: 'bad', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F, at: [1, 2, 1e9 + 1] }], from: null, dia: 6, style: 'dogbone', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: 'x', from: null, dia: 6, style: 'dogbone', side: 'long' },
    { id: 'f2', type: 'cornerrelief', name: 'CornerRelief1', faces: [{ name: F }], from: null, dia: 6, style: 'dogbone', side: 'long', clearance: 0 },
  ],
};
out.defeature = {
  read: [
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [{ name: F, at: [1, 2, 3] }], find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [], find: false, limit: 0.5, holes: false, bosses: false, fillets: false, chamfers: false },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [{ name: F }], find: 1, limit: 5, holes: 0, bosses: null, fillets: 1, chamfers: 'no' },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [{ name: F, at: [8e8, 8e8, 0] }], find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [{ name: F, at: [1, 2] }], find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [{ name: 'x' }], find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [null], find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: 'x', find: true, limit: 5 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [], find: true, limit: 0 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [], find: true, limit: 100001 },
    { id: 'f2', type: 'defeature', name: 'Defeature1', faces: [], find: true, limit: 5 },
  ],
};
const readFeat = (feat) => {
  try { return P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), feat] }).features[1]; }
  catch (e) { return { error: e.message }; }
};
out.read = {
  dome: out.dome.read.map(readFeat), knurl: out.knurl.read.map(readFeat), scaleface: out.scaleface.read.map(readFeat),
  relief: out.relief.read.map(readFeat), defeature: out.defeature.read.map(readFeat),
};
out.dome.read = out.dome.read.map(readFeat); out.knurl.read = out.knurl.read.map(readFeat); out.scaleface.read = out.scaleface.read.map(readFeat);
out.relief.read = out.relief.read.map(readFeat); out.defeature.read = out.defeature.read.map(readFeat);
out.defaults = ['dome', 'knurl', 'scaleface', 'cornerrelief', 'defeature'].map((type) => {
  const p = P.newPart('P');
  return P.addFeature(p, type);
});
out.deps = [P.readPart({ format: 'partcraft', version: 2, name: 'P', features: [sk(), { id: 'f2', type: 'cornerrelief', name: 'CR', faces: [{ name: F }], from: 'f1', dia: 6, style: 'dogbone', side: 'long', clearance: 0 }] }).features[1]]
  .map((f) => P.dependsOn(f));

for (const [k, v] of Object.entries(out)) console.log(k, fnv(JSON.stringify(v)));
