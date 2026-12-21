//! The app's join/cut for `cc_m3d::gridbin`'s binSolid/baseplateSolids: print-solid.js `booleanTris` on the manifold
//! kernel. Triangles are handed to the kernel relative to their middle, then come back on the 1 µm grid.

use cc_m3d::error::{Error, Res};
use cc_m3d::gridbin::BoolOps;
use cc_m3d::omap::FxMap;
use cc_manifold::{Manifold, Mesh, Status};

type Tri = [[f64; 3]; 3];

pub(crate) fn to_manifold(tris: &[Tri], o: [f64; 3]) -> Res<Manifold> {
    let mut key: FxMap<String, u32> = FxMap::default();
    let mut verts: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut kbuf = String::new();
    let mut vid = |p: [f64; 3], verts: &mut Vec<f32>| -> u32 {
        let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        kbuf.clear();
        for (i, x) in q.iter().enumerate() {
            if i > 0 {
                kbuf.push(',');
            }
            cc_m3d::js::push_num(&mut kbuf, cc_m3d::js::round(x * 1e7));
        }
        if let Some(&i) = key.get(&kbuf) {
            return i;
        }
        let i = u32::try_from(verts.len() / 3).unwrap_or(u32::MAX);
        key.insert(kbuf.clone(), i);
        verts.extend(q.iter().map(|&x| x as f32));
        i
    };
    for t in tris {
        let a = vid(t[0], &mut verts);
        let b = vid(t[1], &mut verts);
        let c = vid(t[2], &mut verts);
        if a != b && b != c && a != c {
            idx.extend_from_slice(&[a, b, c]);
        }
    }
    let mut mesh = Mesh::new(3, verts, idx);
    mesh.merge();
    let man = Manifold::from_mesh_unchecked(&mesh);
    if man.status() != Status::NoError || man.is_empty() {
        return Err(Error::Msg("gridbin: an open mesh cannot be joined or cut".into()));
    }
    Ok(man)
}

pub(crate) fn origin(all: &[&[Tri]]) -> [f64; 3] {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for list in all {
        for t in *list {
            for p in t {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
    }
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]
}

pub(crate) fn tris_of(r: &Manifold, o: [f64; 3]) -> Vec<Tri> {
    let g = r.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3);
    let vp = |i: u32, k: usize| -> f32 {
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        g.vert_properties.get(i.saturating_mul(np).saturating_add(k)).copied().unwrap_or(f32::NAN)
    };
    let pt = |i: u32| -> [f64; 3] {
        let r6 = |v: f32, k: usize| cc_m3d::js::round((o[k] + f64::from(v)) * 1e6) / 1e6;
        [r6(vp(i, 0), 0), r6(vp(i, 1), 1), r6(vp(i, 2), 2)]
    };
    g.tri_verts.as_chunks::<3>().0.iter().map(|&[a, b, c]| [pt(a), pt(b), pt(c)]).collect()
}

/// The Boolean modifier's output (modifiers.js applyMod boolean): the kernel's mesh as it comes, no 1 µm grid rounding
/// (the JS reads `g.vertProperties` as they are after the Float32 cast).
pub(crate) fn tris_of_raw(r: &Manifold, o: [f64; 3]) -> Vec<Tri> {
    let g = r.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3);
    let vp = |i: u32, k: usize| -> f32 {
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        g.vert_properties.get(i.saturating_mul(np).saturating_add(k)).copied().unwrap_or(f32::NAN)
    };
    let pt = |i: u32| -> [f64; 3] { [o[0] + f64::from(vp(i, 0)), o[1] + f64::from(vp(i, 1)), o[2] + f64::from(vp(i, 2))] };
    g.tri_verts.as_chunks::<3>().0.iter().map(|&[a, b, c]| [pt(a), pt(b), pt(c)]).collect()
}

/// print-solid.js `booleanTris(M, a, b, 'union'|'subtract')`: a union of the lists, or the first minus the rest.
pub struct ManifoldBool;
impl BoolOps for ManifoldBool {
    fn join(&mut self, parts: &[Vec<Tri>]) -> Res<Vec<Tri>> {
        if parts.len() == 1 {
            return Ok(parts[0].clone());
        }
        let refs: Vec<&[Tri]> = parts.iter().map(Vec::as_slice).collect();
        let o = origin(&refs);
        let mut ms: Vec<Manifold> = Vec::new();
        for p in parts {
            ms.push(to_manifold(p, o)?);
        }
        let r = Manifold::union(&ms);
        if r.is_empty() {
            return Ok(Vec::new());
        }
        Ok(tris_of(&r, o))
    }
    fn cut(&mut self, keep: &[Tri], cutters: &[Tri]) -> Res<Vec<Tri>> {
        if cutters.is_empty() {
            return Ok(keep.to_vec());
        }
        let o = origin(&[keep, cutters]);
        let a = to_manifold(keep, o)?;
        let b = to_manifold(cutters, o)?;
        let r = a.subtract(&b);
        if r.is_empty() {
            return Ok(Vec::new());
        }
        Ok(tris_of(&r, o))
    }
    fn boolean(&mut self, op: &str, a: &[Tri], b: &[Tri]) -> Res<Vec<Tri>> {
        let o = origin(&[a, b]);
        let ma = to_manifold(a, o)?;
        let mb = to_manifold(b, o)?;
        let r = match op {
            "union" => Manifold::union(&[ma, mb]),
            "difference" => ma.subtract(&mb),
            "intersect" => Manifold::intersection(&[ma, mb]),
            _ => return Err(Error::Msg("boolean: unknown op".into())),
        };
        if r.is_empty() {
            return Ok(Vec::new());
        }
        Ok(tris_of_raw(&r, o))
    }
}

impl cc_m3d::woodjoint::SeatOps for ManifoldBool {
    fn overlap_volume(&mut self, a: &[Tri], b: &[Tri]) -> Res<f64> {
        let o = origin(&[a, b]);
        let ma = to_manifold(a, o)?;
        let mb = to_manifold(b, o)?;
        let x = Manifold::intersection(&[ma, mb]);
        Ok(if x.is_empty() { 0.0 } else { x.volume() })
    }
}
