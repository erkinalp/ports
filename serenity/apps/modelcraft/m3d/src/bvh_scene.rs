//! compute/bvh-scene.js — the two-level BVH a whole scene is traced against (0.7 CU.4; RENDER-SPEC § 6.3 v2): one
//! wide BVH per mesh (BLAS, object space) and one wide BVH over the instances (TLAS, world space), all in ONE node
//! buffer with the TLAS first. Ported from `modelcraft-v0.14.0/app/compute/bvh-scene.js`: invAffineRows, buildScene,
//! sceneHit, sceneOccluded, moveInstances, refitMesh, headerWords, sceneBuffers, sceneView, packV2, sceneFromV2.

use crate::bvh_core::{BuildOpts, Tree, TriHit, build_tree, canonical, intersect_tri, tri_boxes};
use crate::bvh_wide::{Ray, WORDS, Wide, new_stack, refit_wide, to_wide, traverse_wide};
use crate::js::is_integer;

/// Inverse of an affine column-major 4 × 4 as three rows (12 numbers: r0.xyz t0, r1.xyz t1, r2.xyz t2).
pub fn inv_affine_rows(m: &[f64; 16]) -> Option<[f64; 12]> {
    let a = m[0];
    let b = m[4];
    let c = m[8];
    let d = m[1];
    let e = m[5];
    let f = m[9];
    let g = m[2];
    let h = m[6];
    let i = m[10];
    let aa = e * i - f * h;
    let bb = -(d * i - f * g);
    let cc = d * h - e * g;
    let det = a * aa + b * bb + c * cc;
    if !det.is_finite() || det.abs() < 1e-300 {
        return None;
    }
    let s = 1.0 / det;
    let r = [
        aa * s,
        -(b * i - c * h) * s,
        (b * f - c * e) * s,
        bb * s,
        (a * i - c * g) * s,
        -(a * f - c * d) * s,
        cc * s,
        -(a * h - b * g) * s,
        (a * e - b * d) * s,
    ];
    let tx = m[12];
    let ty = m[13];
    let tz = m[14];
    Some([
        r[0],
        r[1],
        r[2],
        -(r[0] * tx + r[1] * ty + r[2] * tz),
        r[3],
        r[4],
        r[5],
        -(r[3] * tx + r[4] * ty + r[5] * tz),
        r[6],
        r[7],
        r[8],
        -(r[6] * tx + r[7] * ty + r[8] * tz),
    ])
}

fn world_box(m: &[f64; 16], bx: &[f64; 6]) -> [f64; 6] {
    let mut out = [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for c in 0..8 {
        let x = if c & 1 != 0 { bx[3] } else { bx[0] };
        let y = if c & 2 != 0 { bx[4] } else { bx[1] };
        let z = if c & 4 != 0 { bx[5] } else { bx[2] };
        let wx = m[0] * x + m[4] * y + m[8] * z + m[12];
        let wy = m[1] * x + m[5] * y + m[9] * z + m[13];
        let wz = m[2] * x + m[6] * y + m[10] * z + m[14];
        if wx < out[0] {
            out[0] = wx;
        }
        if wy < out[1] {
            out[1] = wy;
        }
        if wz < out[2] {
            out[2] = wz;
        }
        if wx > out[3] {
            out[3] = wx;
        }
        if wy > out[4] {
            out[4] = wy;
        }
        if wz > out[5] {
            out[5] = wz;
        }
    }
    out
}

/// An instance input (`{mesh, m, material}`): `m` is the column-major object → world matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    pub mesh: usize,
    pub m: Option<[f64; 16]>,
    pub material: Option<f64>,
}
/// A moved instance (`moveInstances` / `refitMesh`): the matrix, optionally keeping the mesh check.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveInstance {
    pub mesh: Option<usize>,
    pub m: [f64; 16],
}
/// A BLAS record: root node, node count, triangle offset/count and its wide tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Blas {
    pub root: usize,
    pub nodes: usize,
    pub tri_offset: usize,
    pub tri_count: usize,
    pub wide: Wide,
}
/// The two-level BVH scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub layout: i64,
    pub nodes: Vec<u32>,
    pub tris: Vec<f32>,
    pub node_count: usize,
    pub tri_count: usize,
    pub tri_mesh: Vec<u32>,
    pub tri_index: Vec<u32>,
    pub inst: Option<Vec<f32>>,
    pub inst_count: usize,
    pub blas: Vec<Blas>,
    pub tlas: Option<Wide>,
    pub inst_boxes: Option<Vec<f64>>,
    pub inst_mats: Option<Vec<[f64; 16]>>,
    pub inst_mesh: Option<Vec<usize>>,
    pub two: bool,
}
impl Scene {
    fn inst_words(&self) -> Vec<u32> {
        match &self.inst {
            Some(inst) => inst.iter().map(|x| x.to_bits()).collect(),
            None => Vec::new(),
        }
    }
}
fn inst_word(inst: &[f32], i: usize) -> u32 {
    inst[i].to_bits()
}
fn set_inst_word(inst: &mut [f32], i: usize, w: u32) {
    inst[i] = f32::from_bits(w);
}

const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Build a scene (`{meshes, instances}`, opts maxLeaf/bins, optional prebuilt trees per mesh).
pub fn build_scene(
    meshes: &[Vec<f32>],
    instances: Option<&[Instance]>,
    max_leaf: f64,
    bins: f64,
    trees: Option<&[Tree]>,
) -> Result<Scene, String> {
    if meshes.is_empty() {
        return Err("bvh: no meshes".to_string());
    }
    let two = instances.is_some();
    let used: Vec<usize> = if two { (0..meshes.len()).collect() } else { vec![0] };
    let mut bin_trees: Vec<Tree> = Vec::new();
    for (i, &mi) in used.iter().enumerate() {
        let t = match trees.and_then(|t| t.get(i)) {
            Some(t) => canonical(t),
            None => {
                canonical(&build_tree(&tri_boxes(&meshes[mi], None), BuildOpts { max_leaf, bins, defer_above: 0.0, axes_longest: true }))
            }
        };
        bin_trees.push(t);
    }
    let mut inst_boxes: Option<Vec<f64>> = None;
    let mut tlas_tree: Option<Tree> = None;
    let mut inst_mats: Option<Vec<[f64; 16]>> = None;
    if let Some(insts) = instances {
        let mats: Vec<[f64; 16]> = insts.iter().map(|it| it.m.unwrap_or(IDENTITY)).collect();
        let mut boxes = vec![0.0f64; insts.len() * 6];
        for (k, it) in insts.iter().enumerate() {
            let t = match bin_trees.get(it.mesh) {
                Some(t) => t,
                None => return Err(format!("bvh: instance {k} names mesh {} which does not exist", it.mesh)),
            };
            let root = [t.bmin[0] as f64, t.bmin[1] as f64, t.bmin[2] as f64, t.bmax[0] as f64, t.bmax[1] as f64, t.bmax[2] as f64];
            let wb = if t.n != 0 { world_box(&mats[k], &root) } else { [0.0; 6] };
            boxes[k * 6..k * 6 + 6].copy_from_slice(&wb);
        }
        tlas_tree = Some(canonical(&build_tree(&boxes, BuildOpts { max_leaf: 2.0, bins, defer_above: 0.0, axes_longest: true })));
        inst_boxes = Some(boxes);
        inst_mats = Some(mats);
    }
    let tlas_wide = match &tlas_tree {
        Some(t) => Some(to_wide(t, 0, 0)?),
        None => None,
    };
    let mut node_cursor = tlas_wide.as_ref().map(|t| t.count).unwrap_or(0);
    let mut tri_cursor = 0usize;
    let mut blas: Vec<Blas> = Vec::new();
    for t in &bin_trees {
        let w = to_wide(t, node_cursor, tri_cursor)?;
        blas.push(Blas { root: node_cursor, nodes: w.count, tri_offset: tri_cursor, tri_count: t.n, wide: w });
        node_cursor += blas.last().unwrap().nodes;
        tri_cursor += t.n;
    }
    let node_count = node_cursor;
    let mut nodes = vec![0u32; node_count * WORDS];
    if let Some(tw) = &tlas_wide {
        nodes[..tw.words.len()].copy_from_slice(&tw.words);
    }
    for r in &blas {
        let o = r.root * WORDS;
        nodes[o..o + r.wide.words.len()].copy_from_slice(&r.wide.words);
    }
    let mut tris = vec![0.0f32; tri_cursor * 12];
    let mut tri_mesh = vec![0u32; tri_cursor];
    let mut tri_index = vec![0u32; tri_cursor];
    for (mi, r) in blas.iter().enumerate() {
        let src = &meshes[used[mi]];
        for s in 0..r.tri_count {
            let p = r.wide.order[s] as usize;
            let dst = (r.tri_offset + s) * 12;
            tris[dst..dst + 12].copy_from_slice(&src[p * 12..p * 12 + 12]);
            tri_mesh[r.tri_offset + s] = mi as u32;
            tri_index[r.tri_offset + s] = p as u32;
        }
    }
    let mut inst_out: Option<Vec<f32>> = None;
    if let Some(insts) = instances {
        let tw = tlas_wide.as_ref().unwrap();
        let mats = inst_mats.as_ref().unwrap();
        let mut inst = vec![0.0f32; insts.len() * 16];
        for s in 0..insts.len() {
            let k = tw.order[s] as usize;
            let rows = inv_affine_rows(&mats[k]).unwrap_or([0.0; 12]);
            for q in 0..12 {
                inst[s * 16 + q] = rows[q] as f32;
            }
            set_inst_word(&mut inst, s * 16 + 12, blas[insts[k].mesh].root as u32);
            set_inst_word(&mut inst, s * 16 + 13, k as u32);
            set_inst_word(&mut inst, s * 16 + 14, insts[k].mesh as u32);
            let mat = match insts[k].material {
                Some(m) if is_integer(m) && m >= 0.0 => m as u32,
                _ => 0xffffffff,
            };
            set_inst_word(&mut inst, s * 16 + 15, mat);
        }
        inst_out = Some(inst);
    }
    let inst_mesh = instances.map(|insts| insts.iter().map(|it| it.mesh).collect::<Vec<usize>>());
    Ok(Scene {
        layout: 2,
        nodes,
        tris,
        node_count,
        tri_count: tri_cursor,
        tri_mesh,
        tri_index,
        inst: inst_out,
        inst_count: instances.map(|i| i.len()).unwrap_or(0),
        blas,
        tlas: tlas_wide,
        inst_boxes,
        inst_mats,
        inst_mesh,
        two,
    })
}

/// A scene hit (`sceneHit`'s out object).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneHit {
    pub t: f64,
    pub slot: i64,
    pub mesh: i64,
    pub tri: i64,
    pub inst: i64,
    pub inst_slot: i64,
    pub u: f64,
    pub v: f64,
}
impl Default for SceneHit {
    fn default() -> SceneHit {
        SceneHit { t: 0.0, slot: -1, mesh: -1, tri: -1, inst: -1, inst_slot: -1, u: 0.0, v: 0.0 }
    }
}

struct Rec {
    slot: i64,
    inst: i64,
    u: f64,
    v: f64,
}

/// Closest hit against the scene's two-level (or one-level) BVH.
pub fn scene_hit(scene: &Scene, o: [f64; 3], d: [f64; 3], tmax: f64, out: &mut SceneHit) -> bool {
    if scene.tri_count == 0 {
        return false;
    }
    let mut rec = Rec { slot: -1, inst: -1, u: 0.0, v: 0.0 };
    let mut tmp = TriHit::default();
    let tris = &scene.tris;
    let mut tri_leaf = |first: usize, count: usize, ray: &Ray, best: f64| -> f64 {
        let mut bt = best;
        for s in first..first + count {
            if intersect_tri(tris, s, ray.ox, ray.oy, ray.oz, ray.dx, ray.dy, ray.dz, 0.0, bt, Some(&mut tmp)) {
                bt = tmp.t;
                rec.slot = s as i64;
                rec.u = tmp.u;
                rec.v = tmp.v;
                rec.inst = ray.inst;
            }
        }
        bt
    };
    let ray = Ray { ox: o[0], oy: o[1], oz: o[2], dx: d[0], dy: d[1], dz: d[2], inst: -1 };
    let t;
    if !scene.two {
        let mut st = new_stack();
        t = traverse_wide(&scene.nodes, 0, &ray, tmax, &mut tri_leaf, false, &mut st);
    } else {
        let inst = scene.inst.as_ref().unwrap();
        let nodes = &scene.nodes;
        let mut inst_leaf = |first: usize, count: usize, r: &Ray, best: f64| -> f64 {
            let mut bt = best;
            for s in first..first + count {
                let k = s * 16;
                let mut lr = Ray::default();
                lr.ox = inst[k] as f64 * r.ox + inst[k + 1] as f64 * r.oy + inst[k + 2] as f64 * r.oz + inst[k + 3] as f64;
                lr.oy = inst[k + 4] as f64 * r.ox + inst[k + 5] as f64 * r.oy + inst[k + 6] as f64 * r.oz + inst[k + 7] as f64;
                lr.oz = inst[k + 8] as f64 * r.ox + inst[k + 9] as f64 * r.oy + inst[k + 10] as f64 * r.oz + inst[k + 11] as f64;
                lr.dx = inst[k] as f64 * r.dx + inst[k + 1] as f64 * r.dy + inst[k + 2] as f64 * r.dz;
                lr.dy = inst[k + 4] as f64 * r.dx + inst[k + 5] as f64 * r.dy + inst[k + 6] as f64 * r.dz;
                lr.dz = inst[k + 8] as f64 * r.dx + inst[k + 9] as f64 * r.dy + inst[k + 10] as f64 * r.dz;
                lr.inst = s as i64;
                let mut stb = new_stack();
                let tt = traverse_wide(nodes, inst_word(inst, k + 12) as usize, &lr, bt, &mut tri_leaf, false, &mut stb);
                if tt < bt {
                    bt = tt;
                }
            }
            bt
        };
        let mut st = new_stack();
        t = traverse_wide(&scene.nodes, 0, &ray, tmax, &mut inst_leaf, false, &mut st);
    }
    if !(t < tmax) || rec.slot < 0 {
        return false;
    }
    out.t = t;
    out.slot = rec.slot;
    out.mesh = if !scene.tri_mesh.is_empty() { scene.tri_mesh[rec.slot as usize] as i64 } else { -1 };
    out.tri = if !scene.tri_index.is_empty() { scene.tri_index[rec.slot as usize] as i64 } else { -1 };
    out.inst_slot = rec.inst;
    out.inst = if rec.inst >= 0 {
        match &scene.inst {
            Some(inst) => inst_word(inst, rec.inst as usize * 16 + 13) as i64,
            None => -1,
        }
    } else {
        -1
    };
    out.u = rec.u;
    out.v = rec.v;
    true
}

/// Any hit against the scene (`sceneOccluded`).
pub fn scene_occluded(scene: &Scene, o: [f64; 3], d: [f64; 3], tmax: f64) -> bool {
    if scene.tri_count == 0 {
        return false;
    }
    let tris = &scene.tris;
    let mut tri_leaf = |first: usize, count: usize, ray: &Ray, best: f64| -> f64 {
        for s in first..first + count {
            if intersect_tri(tris, s, ray.ox, ray.oy, ray.oz, ray.dx, ray.dy, ray.dz, 0.0, best, None) {
                return 0.0;
            }
        }
        f64::INFINITY
    };
    let ray = Ray { ox: o[0], oy: o[1], oz: o[2], dx: d[0], dy: d[1], dz: d[2], inst: -1 };
    if !scene.two {
        let mut st = new_stack();
        return traverse_wide(&scene.nodes, 0, &ray, tmax, &mut tri_leaf, true, &mut st) < tmax;
    }
    let inst = scene.inst.as_ref().unwrap();
    let nodes = &scene.nodes;
    let mut inst_leaf = |first: usize, count: usize, r: &Ray, best: f64| -> f64 {
        for s in first..first + count {
            let k = s * 16;
            let mut lr = Ray::default();
            lr.ox = inst[k] as f64 * r.ox + inst[k + 1] as f64 * r.oy + inst[k + 2] as f64 * r.oz + inst[k + 3] as f64;
            lr.oy = inst[k + 4] as f64 * r.ox + inst[k + 5] as f64 * r.oy + inst[k + 6] as f64 * r.oz + inst[k + 7] as f64;
            lr.oz = inst[k + 8] as f64 * r.ox + inst[k + 9] as f64 * r.oy + inst[k + 10] as f64 * r.oz + inst[k + 11] as f64;
            lr.dx = inst[k] as f64 * r.dx + inst[k + 1] as f64 * r.dy + inst[k + 2] as f64 * r.dz;
            lr.dy = inst[k + 4] as f64 * r.dx + inst[k + 5] as f64 * r.dy + inst[k + 6] as f64 * r.dz;
            lr.dz = inst[k + 8] as f64 * r.dx + inst[k + 9] as f64 * r.dy + inst[k + 10] as f64 * r.dz;
            let mut stb = new_stack();
            if traverse_wide(nodes, inst_word(inst, k + 12) as usize, &lr, best, &mut tri_leaf, true, &mut stb) < best {
                return 0.0;
            }
        }
        f64::INFINITY
    };
    let mut st = new_stack();
    traverse_wide(&scene.nodes, 0, &ray, tmax, &mut inst_leaf, true, &mut st) < tmax
}

/// New matrices for the same instances: world boxes, TLAS refit, inverse rows.
pub fn move_instances(scene: &mut Scene, instances: &[MoveInstance]) -> Result<(), String> {
    if !scene.two {
        return Err("bvh: one-level scene has no instances".to_string());
    }
    if instances.len() != scene.inst_count {
        return Err("bvh: moveInstances needs the same instances (rebuild for added or removed ones)".to_string());
    }
    {
        let inst_mesh = scene.inst_mesh.as_ref().unwrap();
        let inst_mats = scene.inst_mats.as_mut().unwrap();
        let inst_boxes = scene.inst_boxes.as_mut().unwrap();
        let blas = &scene.blas;
        for (k, it) in instances.iter().enumerate() {
            if let Some(mesh) = it.mesh {
                if mesh != inst_mesh[k] {
                    return Err("bvh: moveInstances cannot change an instance's mesh (rebuild)".to_string());
                }
            }
            inst_mats[k] = it.m;
            let r = &blas[inst_mesh[k]];
            let bx = [
                r.wide.boxes[0] as f64,
                r.wide.boxes[1] as f64,
                r.wide.boxes[2] as f64,
                r.wide.boxes[3] as f64,
                r.wide.boxes[4] as f64,
                r.wide.boxes[5] as f64,
            ];
            let wb = if r.tri_count != 0 { world_box(&it.m, &bx) } else { [0.0; 6] };
            inst_boxes[k * 6..k * 6 + 6].copy_from_slice(&wb);
        }
        let inst = scene.inst.as_mut().unwrap();
        for s in 0..scene.inst_count {
            let k = inst_word(inst, s * 16 + 13) as usize;
            let rows = inv_affine_rows(&inst_mats[k]).unwrap_or([0.0; 12]);
            for q in 0..12 {
                inst[s * 16 + q] = rows[q] as f32;
            }
        }
    }
    let inst_boxes = scene.inst_boxes.as_ref().unwrap().clone();
    let tlas = scene.tlas.as_mut().unwrap();
    refit_wide(tlas, &inst_boxes);
    let words = tlas.words.clone();
    scene.nodes[..words.len()].copy_from_slice(&words);
    Ok(())
}

/// A deformed mesh (same triangle count and order): its BLAS and the TLAS are refitted.
pub fn refit_mesh(scene: &mut Scene, mesh: usize, tris: &[f32]) -> Result<(), String> {
    if mesh >= scene.blas.len() {
        return Err("bvh: unknown mesh".to_string());
    }
    if tris.len() != scene.blas[mesh].tri_count * 12 {
        return Err("bvh: refitMesh needs the same triangle count".to_string());
    }
    {
        let r = &mut scene.blas[mesh];
        for s in 0..r.tri_count {
            let p = r.wide.order[s] as usize;
            let dst = (r.tri_offset + s) * 12;
            scene.tris[dst..dst + 12].copy_from_slice(&tris[p * 12..p * 12 + 12]);
        }
        let boxes = tri_boxes(tris, None);
        refit_wide(&mut r.wide, &boxes);
        let root = r.root;
        let words = r.wide.words.clone();
        scene.nodes[root * 16..root * 16 + words.len()].copy_from_slice(&words);
    }
    if scene.two {
        let mats = scene.inst_mats.clone().unwrap();
        let insts: Vec<MoveInstance> = mats.iter().map(|m| MoveInstance { mesh: None, m: *m }).collect();
        move_instances(scene, &insts)?;
    }
    Ok(())
}

/// `headerWords(scene)`: (header word 3, 62, 63) = (nodeCount, instCount, layout).
pub fn header_words(scene: &Scene) -> (u32, u32, u32) {
    (scene.node_count as u32, scene.inst_count as u32, scene.layout as u32)
}

/// The buffers shared with workers (`sceneBuffers`).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBuffers {
    pub nodes: Vec<u32>,
    pub tris: Vec<f32>,
    pub inst: Vec<f32>,
    pub meta: [u32; 4],
}
/// `sceneBuffers(scene)`.
pub fn scene_buffers(scene: &Scene) -> SceneBuffers {
    SceneBuffers {
        nodes: scene.nodes.clone(),
        tris: scene.tris.clone(),
        inst: scene.inst.clone().unwrap_or_default(),
        meta: [u32::from(scene.two), scene.tri_count as u32, scene.inst_count as u32, scene.node_count as u32],
    }
}
/// `sceneView(buffers)`: a scene sceneHit / sceneOccluded can trace (no per-slot mesh/triangle tables).
pub fn scene_view(b: &SceneBuffers) -> Scene {
    let two = b.meta[0] != 0;
    Scene {
        layout: 2,
        nodes: b.nodes.clone(),
        tris: b.tris.clone(),
        node_count: b.meta[3] as usize,
        tri_count: b.meta[1] as usize,
        tri_mesh: Vec::new(),
        tri_index: Vec::new(),
        inst: if two { Some(b.inst.clone()) } else { None },
        inst_count: b.meta[2] as usize,
        blas: Vec::new(),
        tlas: None,
        inst_boxes: None,
        inst_mats: None,
        inst_mesh: None,
        two,
    }
}

/// RENDER-SPEC § 6.3 v2: nodes then instance records in one buffer of 16-word records.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedV2 {
    pub records: Vec<u32>,
    pub tris: Vec<f32>,
    pub tri_mesh: Vec<u32>,
    pub tri_index: Vec<u32>,
    pub header: [u32; 3],
}
/// `packV2(scene)`.
pub fn pack_v2(scene: &Scene) -> PackedV2 {
    let n = scene.node_count;
    let m = scene.inst_count;
    let mut records = vec![0u32; (n + m) * WORDS];
    records[..scene.nodes.len()].copy_from_slice(&scene.nodes);
    if m > 0 {
        let words = scene.inst_words();
        records[n * WORDS..n * WORDS + m * 16].copy_from_slice(&words[..m * 16]);
    }
    PackedV2 {
        records,
        tris: scene.tris.clone(),
        tri_mesh: scene.tri_mesh.clone(),
        tri_index: scene.tri_index.clone(),
        header: [n as u32, m as u32, 2],
    }
}

/// `sceneFromV2({records, tris, header})`: the scene back from the bytes alone; header = words (3, 62, 63).
pub fn scene_from_v2(records: &[u32], tris: &[f32], header: [u32; 3]) -> Scene {
    let n = header[0] as usize;
    let m = header[1] as usize;
    let nodes = records[..n * WORDS].to_vec();
    let inst = if m > 0 { Some((0..m * 16).map(|i| f32::from_bits(records[n * WORDS + i])).collect::<Vec<f32>>()) } else { None };
    Scene {
        layout: 2,
        nodes,
        tris: tris.to_vec(),
        node_count: n,
        tri_count: tris.len() / 12,
        tri_mesh: Vec::new(),
        tri_index: Vec::new(),
        inst,
        inst_count: m,
        blas: Vec::new(),
        tlas: None,
        inst_boxes: None,
        inst_mats: None,
        inst_mesh: None,
        two: m > 0,
    }
}
