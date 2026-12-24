//! print-split.js (0.8 SU.929) — Split for printing: the grid that fits a printer bed, the cut planes, the sampled
//! cut sections, connector specifications and the bed orientation of a piece.
//!
//! Ported from `modelcraft-v0.16.0/app/print-split.js` (0.14.0: `gridForBed`, `gridPlanes`).
//!
//! Slice 1/3 (MOC-001): `SPLIT_DEFAULTS`/`SplitOpts`, `CONNECTORS`, `teethSizes`, `jigsawSizes`, `connSpec`, the
//! plane basis and cut-section grid (`planeBasis`, `sectionSegments`, `sampleSection`), `bbox`, and the bed
//! orientation (`orientPerm`, `parityOf`, `orientForBed`).
//!
//! Slice 2/3 (MOC-002): `splitForPrint` for the simple connectors (peg, key, dovetail, dowel, magnet, none):
//! manifold cuts (`splitByPlane`, `decompose`), the sampled joint regions, connector spots (`spreadPicks`,
//! `dovetailRun`), `connSolids`, engraved numbers (`textSolid`), the piece build, snap and print check, with
//! `print-geom.js` (`triMesh`, `rayNearest`, `nearestDist`, `triPointDist2`) in [`crate::print_geom`].
//!
//! Open for slice 3/3: the jigsaw and teeth connectors (`teethProfile`, `teethMake`, `sharedSlide`, `slideAxis`,
//! `tabOutline`, `jigsawTry`/`jigsawPicks`/`jigsawSolids`; `splitForPrint` reports an error for those two), and the
//! assembly sheet and files (`assemblySheet`, `sheetRows`, `splitFiles`, `splitZip`). cc-manifold has no
//! `Manifold::Simplify` yet, so the final `simplify(SIMPLIFY)` cleanup of a piece after its connector booleans is
//! left out (recorded in docs/gaps.md): the pieces keep the number-stroke slivers the reference removes.

#![allow(clippy::arithmetic_side_effects)]
use std::cmp::Ordering;
use std::collections::BTreeMap;

use std::collections::HashMap;
use std::rc::Rc;

use cc_manifold::{CrossSection, FillRule, Manifold, Status};

use crate::print_geom::{RayHit, TriMesh, nearest_dist, ray_nearest, tri_mesh};
use crate::print3d::{CheckOpts, Mesh, Report, Tri, mesh_from_triangles, print_check, weld};

use cc_m3d::error::{Error, Res};

const PERMS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// `SIMPLIFY`: how far (mm) `simplify` may move a corner when the piece is cleaned after the connector booleans.
pub const SIMPLIFY: f64 = 1e-3;
/// `SNAP`: how far (mm) a 32-bit corner may lie off a plane the split made and still snap back onto it.
pub const SNAP: f64 = 2e-4;

/// `CONNECTORS`: every connector `splitForPrint` knows, in the reference's order.
pub const CONNECTORS: [&str; 8] = ["peg", "key", "dovetail", "dowel", "magnet", "jigsaw", "teeth", "none"];

/// A connector kind (`opts.connector`). `None` means no connectors (the JS `'none'`/unknown fallthrough).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connector {
    #[default]
    Peg,
    Key,
    Dovetail,
    Dowel,
    Magnet,
    Jigsaw,
    Teeth,
    None,
}

impl Connector {
    /// A connector from the option text. Unknown text is `None`, as the reference's `switch` falls through.
    pub fn parse(s: &str) -> Self {
        match s {
            "peg" => Self::Peg,
            "key" => Self::Key,
            "dovetail" => Self::Dovetail,
            "dowel" => Self::Dowel,
            "magnet" => Self::Magnet,
            "jigsaw" => Self::Jigsaw,
            "teeth" => Self::Teeth,
            _ => Self::None,
        }
    }

    /// The option text of a connector (`'none'` for `None`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Peg => "peg",
            Self::Key => "key",
            Self::Dovetail => "dovetail",
            Self::Dowel => "dowel",
            Self::Magnet => "magnet",
            Self::Jigsaw => "jigsaw",
            Self::Teeth => "teeth",
            Self::None => "none",
        }
    }
}

/// `opts.teethShape`: the teeth outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeethShape {
    #[default]
    Square,
    Saw,
}

impl TeethShape {
    /// From the option text: only `"saw"` is a sawtooth; anything else is square.
    pub fn parse(s: &str) -> Self {
        if s == "saw" { Self::Saw } else { Self::Square }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Saw => "saw",
        }
    }
}

/// `opts.teethDir`: `'auto'` (the reference's `'auto'`, `''`, null or a non-integer) or an axis index 0..3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeethDir {
    #[default]
    Auto,
    Axis(usize),
}

impl TeethDir {
    /// From a JS value: an integer in 0..3 is an axis, anything else is `auto`.
    pub fn parse(s: &str) -> Self {
        match s.trim().parse::<f64>() {
            Ok(v) if v.fract() == 0.0 && (0.0..3.0).contains(&v) => Self::Axis(v as usize),
            _ => Self::Auto,
        }
    }
}

/// `SPLIT_DEFAULTS`: every option of `splitForPrint` and its default.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitOpts {
    pub connector: Connector,
    pub clearance: f64,
    pub wall: f64,
    pub per_face: i64,
    pub peg_d: f64,
    pub peg_l: f64,
    pub key_w: f64,
    pub key_l: f64,
    pub dovetail_w: f64,
    pub dovetail_h: f64,
    pub dovetail_angle: f64,
    pub dowel_d: f64,
    pub dowel_l: f64,
    pub magnet_d: f64,
    pub magnet_h: f64,
    pub jigsaw_w: f64,
    pub jigsaw_neck: f64,
    pub jigsaw_l: f64,
    pub jigsaw_h: f64,
    pub teeth_shape: TeethShape,
    pub teeth_n: f64,
    pub teeth_w: f64,
    pub teeth_d: f64,
    pub teeth_dir: TeethDir,
    pub numbers: bool,
    pub text_h: f64,
    pub text_min: f64,
    pub text_depth: f64,
    pub segments: i64,
    pub samples: f64,
    /// `planes`: cut planes `{n, d}` in world mm (they win over `bed`). `None`/empty = automatic.
    pub planes: Option<Vec<PlaneSpec>>,
    /// `bed`: a printer bed `[x, y, z]`; a grid of cuts that fits it (and `extra` for a male connector) is made.
    pub bed: Option<[f64; 3]>,
    /// `place`: connector points per joint label, in world mm. `None` = automatic spots.
    pub place: Option<BTreeMap<String, Vec<[f64; 3]>>>,
}

/// A cut plane `{n, d}` in world mm: the plane `n · x = d` (the normal is normalized by `splitForPrint`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneSpec {
    pub n: [f64; 3],
    pub d: f64,
}

impl Default for SplitOpts {
    fn default() -> Self {
        Self {
            connector: Connector::Peg,
            clearance: 0.2,
            wall: 2.0,
            per_face: 2,
            peg_d: 5.0,
            peg_l: 6.0,
            key_w: 5.0,
            key_l: 6.0,
            dovetail_w: 6.0,
            dovetail_h: 4.0,
            dovetail_angle: 15.0,
            dowel_d: 5.0,
            dowel_l: 20.0,
            magnet_d: 6.0,
            magnet_h: 3.0,
            jigsaw_w: 8.0,
            jigsaw_neck: 0.0,
            jigsaw_l: 0.0,
            jigsaw_h: 0.0,
            teeth_shape: TeethShape::Square,
            teeth_n: 0.0,
            teeth_w: 10.0,
            teeth_d: 6.0,
            teeth_dir: TeethDir::Auto,
            numbers: true,
            text_h: 5.0,
            text_min: 2.5,
            text_depth: 0.6,
            segments: 32,
            samples: 64.0,
            planes: None,
            bed: None,
            place: None,
        }
    }
}

/// `teethSizes(o, length)`: the teeth run's sizes from the options (0 means "from the width").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeethSizes {
    pub n: i64,
    pub pitch: f64,
    pub w: f64,
    pub depth: f64,
}

/// `teethSizes(o, length)`.
pub fn teeth_sizes(o: &SplitOpts, length: f64) -> TeethSizes {
    let d = SplitOpts::default();
    let w0 = if o.teeth_w > 0.0 { o.teeth_w } else { d.teeth_w };
    let n = if o.teeth_n > 0.0 { o.teeth_n.floor() as i64 } else { ((length / w0 + 1e-9).floor() as i64).max(2) };
    let w = if n != 0 { length / n as f64 } else { 0.0 };
    TeethSizes { n, pitch: 2.0 * w, w, depth: if o.teeth_d > 0.0 { o.teeth_d } else { d.teeth_d } }
}

/// The jigsaw tab's sizes (mm): `0` in the options means "from the head".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JigsawSizes {
    pub head: f64,
    pub neck: f64,
    pub len: f64,
}

/// `jigsawSizes(o)`: the neck is kept narrower than the head, and the tab long enough that the head stands clear of
/// the cut with some neck between.
pub fn jigsaw_sizes(o: &SplitOpts) -> JigsawSizes {
    let d = SplitOpts::default();
    let head = if o.jigsaw_w > 0.0 { o.jigsaw_w } else { d.jigsaw_w };
    let neck = (0.9 * head).min(if o.jigsaw_neck > 0.0 { o.jigsaw_neck } else { 0.55 * head });
    let least = head / 2.0 + ((head / 2.0).powi(2) - (neck / 2.0).powi(2)).sqrt() + 0.5;
    let len = least.max(if o.jigsaw_l > 0.0 { o.jigsaw_l } else { head + neck });
    JigsawSizes { head, neck, len }
}

/// What a connector needs: `lateral` is the least distance from its axis to any outside (its size + clearance +
/// wall); `depth_a`/`depth_b` are how deep the holes reach each side of the cut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConnSpec {
    pub kind: Connector,
    pub lateral: f64,
    pub depth_a: f64,
    pub depth_b: f64,
    /// The dovetail's wide (tip) width.
    pub w1: f64,
    /// The teeth's half depth less the clearance (`half = D - clearance`).
    pub half: f64,
    /// The jigsaw's head, neck and length.
    pub head: f64,
    pub neck: f64,
    pub len: f64,
}

/// `connSpec(o)`: `None` when the connector is `none`.
pub fn conn_spec(o: &SplitOpts) -> Option<ConnSpec> {
    let c = o.clearance;
    let w = o.wall;
    match o.connector {
        Connector::Peg => Some(ConnSpec {
            kind: Connector::Peg,
            lateral: o.peg_d / 2.0 + c + w,
            depth_a: 0.0,
            depth_b: o.peg_l + c,
            ..ConnSpec::default()
        }),
        Connector::Key => Some(ConnSpec {
            kind: Connector::Key,
            lateral: o.key_w / 2.0 * std::f64::consts::SQRT_2 + c + w,
            depth_a: 0.0,
            depth_b: o.key_l + c,
            ..ConnSpec::default()
        }),
        Connector::Dovetail => {
            let w1 = o.dovetail_w + 2.0 * o.dovetail_h * (o.dovetail_angle * std::f64::consts::PI / 180.0).tan();
            Some(ConnSpec {
                kind: Connector::Dovetail,
                lateral: w1 / 2.0 + c + w,
                depth_a: 0.0,
                depth_b: o.dovetail_h + c,
                w1,
                ..ConnSpec::default()
            })
        }
        Connector::Dowel => Some(ConnSpec {
            kind: Connector::Dowel,
            lateral: o.dowel_d / 2.0 + c + w,
            depth_a: o.dowel_l / 2.0 + c,
            depth_b: o.dowel_l / 2.0 + c,
            ..ConnSpec::default()
        }),
        Connector::Magnet => Some(ConnSpec {
            kind: Connector::Magnet,
            lateral: o.magnet_d / 2.0 + c + w,
            depth_a: o.magnet_h + c,
            depth_b: o.magnet_h + c,
            ..ConnSpec::default()
        }),
        Connector::Jigsaw => {
            let j = jigsaw_sizes(o);
            Some(ConnSpec {
                kind: Connector::Jigsaw,
                lateral: j.head / 2.0 + c + w,
                depth_a: 0.0,
                depth_b: j.len + c,
                head: j.head,
                neck: j.neck,
                len: j.len,
                ..ConnSpec::default()
            })
        }
        Connector::Teeth => {
            let d = (if o.teeth_d > 0.0 { o.teeth_d } else { SplitOpts::default().teeth_d }) / 2.0 + c;
            Some(ConnSpec { kind: Connector::Teeth, lateral: 0.0, depth_a: d, depth_b: d, half: d - c, ..ConnSpec::default() })
        }
        Connector::None => None,
    }
}

// ---------------------------------------------------------------- small vector helpers

#[inline]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
fn add(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}

#[inline]
fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l != 0.0 { l } else { 1.0 };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A box in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BBox {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// `bbox(tris)`: the box around the triangles.
pub fn bbox(tris: &[[[f64; 3]; 3]]) -> BBox {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for tri in tris {
        for p in tri {
            for k in 0..3 {
                if p[k] < lo[k] {
                    lo[k] = p[k];
                }
                if p[k] > hi[k] {
                    hi[k] = p[k];
                }
            }
        }
    }
    BBox { lo, hi }
}

// ---------------------------------------------------------------- the grid that fits a bed

#[derive(Clone, Debug, PartialEq)]
pub struct BedGrid {
    pub counts: [i64; 3],
    pub cell: [f64; 3],
    pub pieces: i64,
    pub perm: [usize; 3],
    pub slack: f64,
}

/// `gridForBed(size, bed, {extra, maxN})`: the fewest pieces the size cuts into so every cell (grown by `extra` on the
/// axes it is cut along) fits the bed in one of the six orientations; fewer pieces first, then no turning, then the
/// most room left. None when the bed is not valid.
pub fn grid_for_bed(size: [f64; 3], bed: [f64; 3], extra: f64, max_n: i64) -> Option<BedGrid> {
    if bed.iter().any(|b| !(*b > 0.0)) {
        return None;
    }
    let big = bed[0].max(bed[1]).max(bed[2]);
    let lo: Vec<i64> = size.iter().map(|s| (s / big - 1e-9).ceil().max(1.0) as i64).collect();
    let mut best: Option<(BedGrid, usize)> = None;
    let mut nx = lo[0];
    while nx <= max_n {
        if let Some((b, _)) = &best
            && nx * lo[1] * lo[2] > b.pieces
        {
            break;
        }
        let mut ny = lo[1];
        while ny <= max_n {
            if let Some((b, _)) = &best
                && nx * ny * lo[2] > b.pieces
            {
                break;
            }
            let mut nz = lo[2];
            while nz <= max_n {
                let pieces = nx * ny * nz;
                if let Some((b, _)) = &best
                    && pieces > b.pieces
                {
                    break;
                }
                let n = [nx, ny, nz];
                let cell = [size[0] / nx as f64, size[1] / ny as f64, size[2] / nz as f64];
                let ext = [
                    cell[0] + if nx > 1 { extra } else { 0.0 },
                    cell[1] + if ny > 1 { extra } else { 0.0 },
                    cell[2] + if nz > 1 { extra } else { 0.0 },
                ];
                for (pi, p) in PERMS.iter().enumerate() {
                    if !(0..3).all(|k| ext[k] <= bed[p[k]] + 1e-9) {
                        continue;
                    }
                    let slack = (0..3).map(|k| bed[p[k]] - ext[k]).fold(f64::INFINITY, f64::min);
                    let better = match &best {
                        None => true,
                        Some((b, bi)) => {
                            pieces < b.pieces
                                || (pieces == b.pieces
                                    && ((pi == 0) as i32 > (*bi == 0) as i32 || (((pi == 0) == (*bi == 0)) && slack > b.slack + 1e-9)))
                        }
                    };
                    if better {
                        best = Some((BedGrid { counts: n, cell, pieces, perm: *p, slack }, pi));
                    }
                }
                if let Some((b, _)) = &best
                    && b.pieces == pieces
                {
                    break;
                }
                nz += 1;
            }
            ny += 1;
        }
        nx += 1;
    }
    best.map(|(b, _)| b)
}

#[derive(Clone, Debug, PartialEq)]
pub struct CutPlane {
    pub n: [f64; 3],
    pub d: f64,
    pub axis: usize,
}

/// `gridPlanes(lo, hi, counts)`: for each axis, the `counts[k]-1` planes at equal steps between lo and hi.
pub fn grid_planes(lo: [f64; 3], hi: [f64; 3], counts: [i64; 3]) -> Vec<CutPlane> {
    let mut out = Vec::new();
    for k in 0..3 {
        let mut i = 1;
        while i < counts[k] {
            let mut n = [0.0; 3];
            n[k] = 1.0;
            out.push(CutPlane { n, d: lo[k] + (hi[k] - lo[k]) * i as f64 / counts[k] as f64, axis: k });
            i += 1;
        }
    }
    out
}

// ---------------------------------------------------------------- a cut through the model, sampled in its plane

/// The plane's in-plane axes: `u = v × n`, `v` world up projected (or world Y), so `u × v = n`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneBasis {
    pub u: [f64; 3],
    pub v: [f64; 3],
}

/// `planeBasis(n)`.
pub fn plane_basis(n: [f64; 3]) -> PlaneBasis {
    let mut v = [0.0, 0.0, 1.0];
    if n[2].abs() > 0.9 {
        v = [0.0, 1.0, 0.0];
    }
    let s = dot(v, n);
    v = norm([v[0] - n[0] * s, v[1] - n[1] * s, v[2] - n[2] * s]);
    PlaneBasis { u: cross(v, n), v }
}

/// `sectionSegments(L, n, d, B)`: the cut through the local triangles, as in-plane segments `[a, b]` in mm.
pub fn section_segments(tris: &[[[f64; 3]; 3]], n: [f64; 3], d: f64, b: &PlaneBasis) -> Vec<[[f64; 2]; 2]> {
    let mut segs = Vec::new();
    for tri in tris {
        let s = [dot(n, tri[0]) - d, dot(n, tri[1]) - d, dot(n, tri[2]) - d];
        let pos = [s[0] >= 0.0, s[1] >= 0.0, s[2] >= 0.0];
        if pos[0] == pos[1] && pos[1] == pos[2] {
            continue;
        }
        let mut pts: Vec<[f64; 2]> = Vec::with_capacity(2);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if pos[i] == pos[j] {
                continue;
            }
            let k = s[i] / (s[i] - s[j]);
            let p = add(tri[i], [tri[j][0] - tri[i][0], tri[j][1] - tri[i][1], tri[j][2] - tri[i][2]], k);
            pts.push([dot(p, b.u), dot(p, b.v)]);
        }
        if pts.len() == 2 {
            segs.push([pts[0], pts[1]]);
        }
    }
    segs
}

/// A sampled cut section: a grid in the plane's `(u, v)` axes with the inside mask and the distance (mm) to the
/// outline for each inside sample.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionSample {
    pub u0: f64,
    pub v0: f64,
    pub step: f64,
    pub nu: usize,
    pub nv: usize,
    pub inside: Vec<u8>,
    pub dist: Vec<f64>,
}

#[inline]
fn seg_d2(segs: &[[[f64; 2]; 2]], s: usize, u: f64, v: f64) -> f64 {
    let a = segs[s][0][0];
    let b = segs[s][0][1];
    let dx = segs[s][1][0] - a;
    let dy = segs[s][1][1] - b;
    let l2 = dx * dx + dy * dy;
    let tt = if l2 != 0.0 { (((u - a) * dx + (v - b) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let x = a + dx * tt - u;
    let y = b + dy * tt - v;
    x * x + y * y
}

#[allow(clippy::too_many_arguments)]
fn relax_cell(
    segs: &[[[f64; 2]; 2]],
    nu: usize,
    nv: usize,
    u0: f64,
    v0: f64,
    step: f64,
    i: usize,
    j: usize,
    di: i64,
    dj: i64,
    best: &mut [f64],
    near: &mut [i32],
) {
    let a = j as i64 + dj;
    let b = i as i64 + di;
    if a < 0 || b < 0 || a >= nv as i64 || b >= nu as i64 {
        return;
    }
    let (a, b) = (a as usize, b as usize);
    let sg = near[a * nu + b];
    let id = j * nu + i;
    if sg < 0 || sg == near[id] {
        return;
    }
    let d2 = seg_d2(segs, sg as usize, u0 + (i as f64 + 0.5) * step, v0 + (j as f64 + 0.5) * step);
    if d2 < best[id] {
        best[id] = d2;
        near[id] = sg;
    }
}

/// `sampleSection(segs, samples)`: samples on a grid over the section — inside (crossings along each row) and the
/// distance to the outline (exact in the cells the outline crosses, then carried across the grid by two raster
/// passes over the 8 neighbours). `None` when there is no segment.
pub fn sample_section(segs: &[[[f64; 2]; 2]], samples: f64) -> Option<SectionSample> {
    let ns = segs.len();
    if ns == 0 {
        return None;
    }
    let mut u0 = f64::INFINITY;
    let mut v0 = f64::INFINITY;
    let mut u1 = f64::NEG_INFINITY;
    let mut v1 = f64::NEG_INFINITY;
    for seg in segs {
        for p in seg {
            if p[0] < u0 {
                u0 = p[0];
            }
            if p[0] > u1 {
                u1 = p[0];
            }
            if p[1] < v0 {
                v0 = p[1];
            }
            if p[1] > v1 {
                v1 = p[1];
            }
        }
    }
    let step = ((u1 - u0).max(v1 - v0) / samples).max(0.2);
    let nu = ((u1 - u0) / step).ceil().max(1.0) as usize;
    let nv = ((v1 - v0) / step).ceil().max(1.0) as usize;
    let n = nu.saturating_mul(nv);
    let cu = |u: f64| -> usize { ((u - u0) / step).floor().clamp(0.0, (nu.saturating_sub(1)) as f64) as usize };
    let cv = |v: f64| -> usize { ((v - v0) / step).floor().clamp(0.0, (nv.saturating_sub(1)) as f64) as usize };
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); nv];
    let mut cells: Vec<Option<Vec<usize>>> = vec![None; n];
    for (s, seg) in segs.iter().enumerate() {
        let (a, b, c, e) = (seg[0][0], seg[0][1], seg[1][0], seg[1][1]);
        let j0 = cv(b.min(e));
        let j1 = cv(b.max(e));
        let i0 = cu(a.min(c));
        let i1 = cu(a.max(c));
        for j in j0..=j1 {
            rows[j].push(s);
            for i in i0..=i1 {
                cells[j * nu + i].get_or_insert_with(Vec::new).push(s);
            }
        }
    }
    let mut inside = vec![0u8; n];
    let mut dist = vec![0.0f64; n];
    let mut xs: Vec<f64> = Vec::new();
    for (j, row) in rows.iter().enumerate() {
        let v = v0 + (j as f64 + 0.5) * step;
        xs.clear();
        for &s in row {
            let seg = segs[s];
            let (b, e) = (seg[0][1], seg[1][1]);
            if (b > v) == (e > v) {
                continue;
            }
            let (a, c) = (seg[0][0], seg[1][0]);
            xs.push(a + (v - b) * (c - a) / (e - b));
        }
        xs.sort_by(|p, q| p.partial_cmp(q).unwrap_or(Ordering::Equal));
        let mut k = 0usize;
        for i in 0..nu {
            let u = u0 + (i as f64 + 0.5) * step;
            while k < xs.len() && xs[k] < u {
                k += 1;
            }
            inside[j * nu + i] = (k & 1) as u8;
        }
    }
    // nearest outline segment per sample: exact in the cells the outline crosses, then carried across the grid by
    // two raster passes over the 8 neighbours (each candidate measured exactly)
    let mut near: Vec<i32> = vec![-1; n];
    let mut best: Vec<f64> = vec![f64::INFINITY; n];
    for j in 0..nv {
        for i in 0..nu {
            let Some(list) = cells[j * nu + i].as_ref() else { continue };
            for jj in j.saturating_sub(1)..=(j + 1).min(nv.saturating_sub(1)) {
                for ii in i.saturating_sub(1)..=(i + 1).min(nu.saturating_sub(1)) {
                    let id = jj * nu + ii;
                    let su = u0 + (ii as f64 + 0.5) * step;
                    let sv = v0 + (jj as f64 + 0.5) * step;
                    for &sg in list {
                        let d2 = seg_d2(segs, sg, su, sv);
                        if d2 < best[id] {
                            best[id] = d2;
                            near[id] = sg as i32;
                        }
                    }
                }
            }
        }
    }
    for _pass in 0..2 {
        for j in 0..nv {
            for i in 0..nu {
                relax_cell(segs, nu, nv, u0, v0, step, i, j, -1, 0, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, -1, -1, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 0, -1, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 1, -1, &mut best, &mut near);
            }
            for i in (0..nu).rev() {
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 1, 0, &mut best, &mut near);
            }
        }
        for j in (0..nv).rev() {
            for i in (0..nu).rev() {
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 1, 0, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 1, 1, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, 0, 1, &mut best, &mut near);
                relax_cell(segs, nu, nv, u0, v0, step, i, j, -1, 1, &mut best, &mut near);
            }
            for i in 0..nu {
                relax_cell(segs, nu, nv, u0, v0, step, i, j, -1, 0, &mut best, &mut near);
            }
        }
    }
    for id in 0..n {
        if inside[id] != 0 {
            dist[id] = best[id].sqrt();
        }
    }
    Some(SectionSample { u0, v0, step, nu, nv, inside, dist })
}

// ---------------------------------------------------------------- laying pieces on the bed

/// `parityOf(p)`: `-1` for an odd axis order (a proper turn flips one axis), `1` for an even one.
pub fn parity_of(p: [usize; 3]) -> f64 {
    let n = (p[0] > p[1]) as u8 + (p[0] > p[2]) as u8 + (p[1] > p[2]) as u8;
    if n % 2 == 1 { -1.0 } else { 1.0 }
}

/// `orientPerm(bb, bed)`: the first axis order (old axis k → bed axis p[k]) in which the box fits, unturned first.
pub fn orient_perm(lo: [f64; 3], hi: [f64; 3], bed: [f64; 3]) -> Option<[usize; 3]> {
    let s = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    PERMS.iter().copied().find(|p| (0..3).all(|k| s[k] <= bed[p[k]] + 1e-6))
}

/// The piece turned in 90° steps so it fits the bed, standing on z = 0 at x, y ≥ 0.
#[derive(Clone, Debug, PartialEq)]
pub struct OrientResult {
    pub mesh: Mesh,
    pub perm: [usize; 3],
    pub fits: bool,
}

/// `orientForBed(mesh, bed)`: the piece turned in 90° steps so it fits the bed (as it is when it already fits), moved
/// to stand on z = 0 at x, y ≥ 0. An odd axis order flips z so it stays a turn, not a mirror.
pub fn orient_for_bed(mesh: &Mesh, bed: Option<[f64; 3]>) -> OrientResult {
    let nv = mesh.positions.len() / 3;
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for i in 0..nv {
        for k in 0..3 {
            let x = mesh.positions.get(i * 3 + k).copied().unwrap_or(f64::NAN);
            if x < lo[k] {
                lo[k] = x;
            }
            if x > hi[k] {
                hi[k] = x;
            }
        }
    }
    let perm = bed.and_then(|b| orient_perm(lo, hi, b));
    let p = perm.unwrap_or([0, 1, 2]);
    let q = [0, 1, 2].map(|m| p.iter().position(|&x| x == m).unwrap_or(m));
    let sgn = [1.0, 1.0, parity_of(p)];
    let mut out = vec![0.0f64; mesh.positions.len()];
    let mut nlo = [f64::INFINITY; 3];
    for i in 0..nv {
        for k in 0..3 {
            let v = sgn[k] * mesh.positions.get(i * 3 + q[k]).copied().unwrap_or(f64::NAN);
            if let Some(slot) = out.get_mut(i * 3 + k) {
                *slot = v;
            }
            if v < nlo[k] {
                nlo[k] = v;
            }
        }
    }
    for i in 0..nv {
        for (k, &n) in nlo.iter().enumerate() {
            if let Some(slot) = out.get_mut(i * 3 + k) {
                *slot -= n;
            }
        }
    }
    OrientResult {
        mesh: Mesh { positions: out, indices: mesh.indices.clone(), colors: mesh.colors.clone(), degenerate: mesh.degenerate },
        perm: p,
        fits: bed.is_none() || perm.is_some(),
    }
}

// ---------------------------------------------------------------- manifold in and out

type Tri3 = [[f64; 3]; 3];

/// A manifold's mesh as positions (local mm) and triangle indices (`localMesh`).
struct LocalMesh {
    positions: Vec<f64>,
    indices: Vec<u32>,
}

/// `toManifold(M, tris, o)`: triangles welded on a 10 nm grid around the origin `o`, then a Manifold. An open mesh
/// is the `'open'` error.
fn to_manifold(tris: &[Tri3], o: [f64; 3]) -> Res<Manifold> {
    let mut key: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut verts: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for tri in tris {
        let mut ids = [0u32; 3];
        for (k, p) in tri.iter().enumerate() {
            let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
            let key3 = (cc_m3d::js::round(q[0] * 1e5) as i64, cc_m3d::js::round(q[1] * 1e5) as i64, cc_m3d::js::round(q[2] * 1e5) as i64);
            let i = match key.get(&key3) {
                Some(&i) => i,
                None => {
                    let i = u32::try_from(verts.len() / 3).unwrap_or(u32::MAX);
                    key.insert(key3, i);
                    verts.extend(q.iter().map(|&x| x as f32));
                    i
                }
            };
            ids[k] = i;
        }
        if ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2] {
            idx.extend_from_slice(&ids);
        }
    }
    let mut mesh = cc_manifold::Mesh::new(3, verts, idx);
    mesh.merge();
    let man = Manifold::from_mesh_unchecked(&mesh);
    if man.status() != Status::NoError || man.is_empty() {
        return Err(Error::Msg("open".into()));
    }
    Ok(man)
}

/// `localMesh(man)`: a manifold's mesh as local positions and indices.
fn local_mesh(man: &Manifold) -> LocalMesh {
    let g = man.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3).max(1);
    let nv = g.vert_properties.len() / np;
    let mut positions = vec![0.0f64; nv * 3];
    for i in 0..nv {
        for k in 0..3 {
            positions[i * 3 + k] = f64::from(g.vert_properties.get(i * np + k).copied().unwrap_or(f32::NAN));
        }
    }
    LocalMesh { positions, indices: g.tri_verts.clone() }
}

/// `worldTris(lm, o)`: the local mesh's triangles moved by `o`.
fn world_tris(lm: &LocalMesh, o: [f64; 3]) -> Vec<Tri3> {
    let p = |i: u32| -> [f64; 3] {
        let i = usize::try_from(i).unwrap_or(0);
        let g = |k: usize| lm.positions.get(i.saturating_mul(3).saturating_add(k)).copied().unwrap_or(f64::NAN);
        [g(0) + o[0], g(1) + o[1], g(2) + o[2]]
    };
    lm.indices.as_chunks::<3>().0.iter().map(|&[a, b, c]| [p(a), p(b), p(c)]).collect()
}

/// `triMesh(localMesh(man))`: the geometry queries over a local mesh.
fn local_tri_mesh(lm: &LocalMesh) -> TriMesh {
    let m = Mesh { positions: lm.positions.clone(), indices: lm.indices.clone(), colors: None, degenerate: 0.0 };
    tri_mesh(&m)
}

/// `RAY`: a direction no model edge lines up with by accident.
fn ray_dir() -> [f64; 3] {
    norm([0.3613, 0.4817, 0.7983])
}

/// `insideT(T, p)`: is the point inside the solid, by a ray cast along [`ray_dir`]?
fn inside_t(t: &TriMesh, p: [f64; 3]) -> bool {
    let mut hit = RayHit { tri: -1, back: false };
    let d = ray_nearest(t, p, ray_dir(), 0.0, f64::INFINITY, None, Some(&mut hit));
    d >= 0.0 && hit.back
}

// ---------------------------------------------------------------- connector solids and numbers

fn frame_mat(x: [f64; 3], ax: [f64; 3], ay: [f64; 3], az: [f64; 3]) -> [f64; 16] {
    [ax[0], ax[1], ax[2], 0.0, ay[0], ay[1], ay[2], 0.0, az[0], az[1], az[2], 0.0, x[0], x[1], x[2], 1.0]
}

/// `boxHull(M, x0, x1, y0, y1, z0, z1)`: the hull of the box's eight corners.
fn box_hull(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Manifold {
    let mut pts = Vec::with_capacity(8);
    for x in [x0, x1] {
        for y in [y0, y1] {
            for z in [z0, z1] {
                pts.push([x, y, z]);
            }
        }
    }
    Manifold::hull_points(&pts)
}

/// `cyl(M, r, z0, z1, seg, rTop)`: a cylinder (or cone) from z0 to z1.
fn cyl(r: f64, z0: f64, z1: f64, seg: i64, r_top: f64) -> Manifold {
    let seg = i32::try_from(seg).unwrap_or(i32::MAX);
    Manifold::cylinder(z1 - z0, r, r_top, seg, false).translate([0.0, 0.0, z0])
}

/// A round hole whose flat sides (not its corners) lie at radius `r`, so the faceting never eats into the clearance.
fn hole(r: f64, z0: f64, z1: f64, seg: i64) -> Manifold {
    let rr = r / (core::f64::consts::PI / seg as f64).cos();
    cyl(rr, z0, z1, seg, rr)
}

/// The male part (on A, frame z = out of A into B), the hole (in B; in A too for dowels and magnets) and the pin,
/// in frame coordinates.
#[derive(Default)]
struct ConnSolids {
    male: Option<Manifold>,
    hole_b: Option<Manifold>,
    hole_a: Option<Manifold>,
    pin: Option<Manifold>,
}

/// `connSolids(M, o, spec, len)`.
fn conn_solids(o: &SplitOpts, spec: &ConnSpec, len: [f64; 2]) -> ConnSolids {
    let c = o.clearance;
    let seg = o.segments;
    let root = 0.5;
    let mut out = ConnSolids::default();
    match spec.kind {
        Connector::Peg => {
            let r = o.peg_d / 2.0;
            let l = o.peg_l;
            let ch = 0.5f64.min(r / 3.0);
            out.male = Some(Manifold::union(&[cyl(r, -root, l - ch, seg, r), cyl(r, l - ch, l, seg, r - ch)]));
            out.hole_b = Some(hole(r + c, -root, l + c, seg));
        }
        Connector::Key => {
            let h = o.key_w / 2.0;
            let l = o.key_l;
            out.male = Some(box_hull(-h, h, -h, h, -root, l));
            out.hole_b = Some(box_hull(-h - c, h + c, -h - c, h + c, -root, l + c));
        }
        Connector::Dovetail => {
            // runs along frame x over [len[0], len[1]]; narrow at the cut (root width W0), wide at the tip (W1)
            let h = o.dovetail_h;
            let w0 = o.dovetail_w / 2.0;
            let w1 = spec.w1 / 2.0;
            let (a, b) = (len[0], len[1]);
            let tz = |z: f64, w: f64| w0 + (w1 - w0) * (z / h) + w;
            let prism = |g: f64, top: f64| -> Manifold {
                let mut pts = Vec::with_capacity(8);
                for x in [a - g, b + g] {
                    pts.push([x, -tz(-root, g), -root]);
                    pts.push([x, tz(-root, g), -root]);
                    pts.push([x, -tz(top, g), top]);
                    pts.push([x, tz(top, g), top]);
                }
                Manifold::hull_points(&pts)
            };
            out.male = Some(prism(0.0, h));
            out.hole_b = Some(prism(c, h + c));
        }
        Connector::Dowel => {
            let r = o.dowel_d / 2.0;
            let d = o.dowel_l / 2.0 + c;
            out.hole_b = Some(hole(r + c, -root, d, seg));
            out.hole_a = Some(hole(r + c, -d, root, seg));
            let l = o.dowel_l - c;
            let ch = 0.5f64.min(r / 3.0); // a printed pin, chamfered both ends
            out.pin = Some(Manifold::union(&[cyl(r - ch, 0.0, ch, seg, r), cyl(r, ch, l - ch, seg, r), cyl(r, l - ch, l, seg, r - ch)]));
        }
        Connector::Magnet => {
            let r = o.magnet_d / 2.0 + c;
            let d = o.magnet_h + c;
            out.hole_b = Some(hole(r, -root, d, seg));
            out.hole_a = Some(hole(r, -d, root, seg));
        }
        _ => {}
    }
    out
}

/// `textSolid(M, text, h, z0, z1)`: text as one solid in frame coordinates, centred on the origin, reading along +x
/// with +y up, z from z0 to z1. Each stroke is a square-ended rectangle; their outline is joined in 2D, simplified
/// at 0.01 mm and extruded.
pub fn text_solid(text: &str, h: f64, z0: f64, z1: f64) -> Option<Manifold> {
    let sw = 0.6f64.max(h * 0.14);
    let strokes = crate::strokefont::text_strokes(text, h, 1.0, 0.0);
    let (ox, oy) = (-strokes.width / 2.0, -h / 2.0);
    let mut polys: Vec<Vec<[f64; 2]>> = Vec::new();
    for l in &strokes.lines {
        for i in 0..l.len().saturating_sub(1) {
            let p = [l[i][0] + ox, l[i][1] + oy];
            let q = [l[i + 1][0] + ox, l[i + 1][1] + oy];
            let mut dx = q[0] - p[0];
            let mut dy = q[1] - p[1];
            let len = dx.hypot(dy);
            if len < 1e-9 {
                dx = 1.0;
                dy = 0.0;
            } else {
                dx /= len;
                dy /= len;
            }
            let r = sw / 2.0;
            let (nx, ny) = (-dy * r, dx * r);
            let (ex, ey) = (dx * r, dy * r);
            polys.push(vec![
                [p[0] - ex - nx, p[1] - ey - ny],
                [q[0] + ex - nx, q[1] + ey - ny],
                [q[0] + ex + nx, q[1] + ey + ny],
                [p[0] - ex + nx, p[1] - ey + ny],
            ]);
        }
    }
    if polys.is_empty() {
        return None;
    }
    let cs = CrossSection::new(&polys, FillRule::NonZero);
    let clean = cs.simplify(0.01);
    Some(Manifold::extrude(&clean.to_polygons(), z1 - z0, 0, 0.0, [1.0, 1.0]).translate([0.0, 0.0, z0]))
}

/// `textBox(text, h)`: the width and height the number's outline takes.
pub fn text_box(text: &str, h: f64) -> (f64, f64) {
    let sw = 0.6f64.max(h * 0.14);
    (crate::strokefont::text_width(text, h, 1.0) + sw, h + sw)
}

// ---------------------------------------------------------------- connector spots

/// A spot in the cut plane plus, for a dovetail, the run it slides in from.
#[derive(Clone, Copy, Debug)]
pub struct DovetailRun {
    /// true: along the plane's U axis; false: along V.
    pub along_u: bool,
    /// The run's ends along that axis, in mm from the spot.
    pub len: [f64; 2],
    /// How many ends leave through the model's outside (1: a stopped dovetail, 2: both open).
    pub open: i32,
    pub span: f64,
}

/// `clearOf(c, x)`: distance from x to an occupied strip (a circle when `dir` is None).
fn clear_of(c: &Occupied, x: [f64; 3]) -> f64 {
    let dx = [x[0] - c.x[0], x[1] - c.x[1], x[2] - c.x[2]];
    if let Some(dir) = c.dir {
        let along = dot(dx, dir);
        (dx[0] - dir[0] * along).hypot(dx[1] - dir[1] * along).hypot(dx[2] - dir[2] * along)
    } else {
        dx[0].hypot(dx[1]).hypot(dx[2])
    }
}

#[derive(Clone, Copy, Debug)]
struct Occupied {
    x: [f64; 3],
    dir: Option<[f64; 3]>,
    r: f64,
}

/// `spreadPicks(Q, S, room, k, lat, check)`: up to k spots spread along the region's long axis: the region's good
/// samples `Q` are cut into k slices by their position along the principal axis, and each slice gives its sample
/// with the most room that also passes the 3D check and stays 2·lat from the spots already taken.
pub fn spread_picks<F, G>(q: &[usize], s: &SectionSample, room: F, k: usize, lat: f64, mut check: G) -> Vec<usize>
where
    F: Fn(usize) -> f64,
    G: FnMut(usize) -> bool,
{
    let xy = |id: usize| -> [f64; 2] {
        let i = id % s.nu;
        [s.u0 + (i as f64 + 0.5) * s.step, s.v0 + ((id - i) / s.nu) as f64 * s.step + 0.5 * s.step]
    };
    let p: Vec<[f64; 2]> = q.iter().map(|&id| xy(id)).collect();
    let mut mu = 0.0;
    let mut mv = 0.0;
    for q in &p {
        mu += q[0];
        mv += q[1];
    }
    mu /= p.len() as f64;
    mv /= p.len() as f64;
    let (mut suu, mut svv, mut suv) = (0.0, 0.0, 0.0);
    for q in &p {
        suu += (q[0] - mu).powi(2);
        svv += (q[1] - mv).powi(2);
        suv += (q[0] - mu) * (q[1] - mv);
    }
    let th = 0.5 * (2.0 * suv).atan2(suu - svv);
    let ax = [th.cos(), th.sin()];
    let proj: Vec<f64> = p.iter().map(|q| (q[0] - mu) * ax[0] + (q[1] - mv) * ax[1]).collect();
    let mut order: Vec<usize> = (0..q.len()).collect();
    order.sort_by(|&a, &b| proj[a].partial_cmp(&proj[b]).unwrap_or(Ordering::Equal));
    let mut picks = Vec::new();
    let mut pick_xy: Vec<[f64; 2]> = Vec::new();
    for sl in 0..k {
        let start = order.len() * sl / k;
        let end = order.len() * (sl + 1) / k;
        let slice = &order[start..end];
        if slice.is_empty() {
            continue;
        }
        let mut cu = 0.0;
        let mut cv = 0.0;
        for &i in slice {
            cu += p[i][0];
            cv += p[i][1];
        }
        cu /= slice.len() as f64;
        cv /= slice.len() as f64;
        // room inside the slice: an inner slice boundary counts as an edge, so each spot sits in the middle of its own share
        let s_lo = proj[slice[0]];
        let s_hi = proj[slice[slice.len() - 1]];
        let rs = |i: usize| -> f64 {
            let a = if sl > 0 { proj[i] - s_lo } else { f64::INFINITY };
            let b = if sl < k - 1 { s_hi - proj[i] } else { f64::INFINITY };
            room(q[i]).min(a).min(b)
        };
        let dist_c = |i: usize| -> f64 { (p[i][0] - cu).hypot(p[i][1] - cv) };
        let mut ranked = slice.to_vec();
        ranked.sort_by(|&a, &b| {
            let d1 = rs(b) - rs(a);
            if d1 != 0.0 && !d1.is_nan() {
                return d1.partial_cmp(&0.0).unwrap_or(Ordering::Equal);
            }
            let d2 = dist_c(a) - dist_c(b);
            if d2 != 0.0 && !d2.is_nan() { d2.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { Ordering::Equal }
        });
        // within a step of the most room, nearest the slice's middle wins
        let top = rs(ranked[0]);
        let mut near: Vec<usize> = ranked.iter().copied().filter(|&i| rs(i) >= top - s.step * 0.75).collect();
        near.sort_by(|&a, &b| {
            let d = dist_c(a) - dist_c(b);
            if d != 0.0 && !d.is_nan() { d.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { Ordering::Equal }
        });
        let mut tries: Vec<usize> = near.clone();
        for &i in &ranked {
            if !near.contains(&i) {
                tries.push(i);
            }
        }
        tries.truncate(400);
        for &i in &tries {
            if pick_xy.iter().any(|qq| (qq[0] - p[i][0]).hypot(qq[1] - p[i][1]) < 2.0 * lat) {
                continue;
            }
            if !check(q[i]) {
                continue;
            }
            picks.push(q[i]);
            pick_xy.push(p[i]);
            break;
        }
    }
    picks
}

/// `dovetailRun(R, id, spec, o, Dmax)`: a dovetail through sample `id` runs along U or V and must leave the model
/// through its outside at one end at least (it slides in from there); an end that would meet another cut plane
/// stops `lateral` short of where the samples stop being clear of that plane (a stopped dovetail). Both ends open
/// is preferred, then the shorter run.
pub fn dovetail_run(
    s: &SectionSample,
    reg: &[usize],
    dpl: &[f64],
    id: usize,
    spec: &ConnSpec,
    wall: f64,
    d_max: f64,
) -> Option<DovetailRun> {
    let i0 = id % s.nu;
    let j0 = (id - i0) / s.nu;
    let mut tries: Vec<DovetailRun> = Vec::new();
    for along_u in [true, false] {
        let (di, dj): (i64, i64) = if along_u { (1, 0) } else { (0, 1) };
        let mut ends = [0.0f64; 2];
        let mut open = 0i32;
        for (ei, sgn) in [-1i64, 1i64].iter().enumerate() {
            let mut i = i0 as i64;
            let mut j = j0 as i64;
            let mut steps = 0i64;
            let mut out = false;
            loop {
                let ni = i + sgn * di;
                let nj = j + sgn * dj;
                let in_grid = ni >= 0 && nj >= 0 && (ni as usize) < s.nu && (nj as usize) < s.nv;
                if in_grid {
                    let nid = (nj as usize) * s.nu + ni as usize;
                    if s.inside.get(nid).copied().unwrap_or(0) == 0 {
                        out = true; // leaves through the outside
                        break;
                    }
                    if !reg.contains(&nid) || dpl.get(nid).copied().unwrap_or(f64::INFINITY) < spec.lateral + d_max {
                        break; // nears another cut plane
                    }
                } else {
                    out = true;
                    break;
                }
                i = ni;
                j = nj;
                steps += 1;
            }
            if out {
                open += 1;
                ends[ei] = *sgn as f64 * ((steps as f64 + 0.5) * s.step + wall + 1.0);
            } else {
                ends[ei] = *sgn as f64 * (steps as f64 * s.step - spec.lateral).max(0.0);
            }
        }
        let span = ends[1] - ends[0];
        if open > 0 && span >= 2.0 * spec.lateral {
            tries.push(DovetailRun { along_u, len: ends, open, span });
        }
    }
    if tries.is_empty() {
        return None;
    }
    tries.sort_by(|a, b| {
        let d = (b.open - a.open) as f64;
        if d != 0.0 {
            return d.partial_cmp(&0.0).unwrap_or(Ordering::Equal);
        }
        let s = a.span - b.span;
        if s != 0.0 && !s.is_nan() { s.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { Ordering::Equal }
    });
    tries.first().copied()
}

// ---------------------------------------------------------------- the split

/// One connector of a joint (`{kind, at, n, dir?, open?}`; slice 3/3 fills the teeth fields).
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectorOut {
    pub kind: Connector,
    pub at: [f64; 3],
    pub n: [f64; 3],
    /// A dovetail's (or jigsaw's) slide direction.
    pub dir: Option<[f64; 3]>,
    /// A dovetail's open ends: 1 = a stopped dovetail.
    pub open: Option<i32>,
    /// Teeth: the shape, count, tooth width, depth and the drawn outline (slice 3/3).
    pub shape: Option<TeethShape>,
    pub count: Option<i64>,
    pub w: Option<f64>,
    pub depth: Option<f64>,
    pub lines: Vec<Vec<[f64; 3]>>,
}

/// An engraved number (`{at, h}`).
#[derive(Clone, Debug, PartialEq)]
pub struct LabelOut {
    pub at: [f64; 3],
    pub h: f64,
}

/// One joint between two pieces (`{id, a, b, label, plane, area, connectors, labels, notes}`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JointOut {
    pub id: usize,
    pub a: usize,
    pub b: usize,
    pub label: String,
    pub plane: usize,
    pub area: f64,
    pub connectors: Vec<ConnectorOut>,
    pub labels: Vec<LabelOut>,
    pub notes: Vec<String>,
}

/// One piece (`{number, tris, mesh, check, lo, hi, size, volume, fits, joints}`).
#[derive(Clone, Debug)]
pub struct PieceOut {
    pub number: usize,
    pub tris: Vec<Tri3>,
    pub mesh: Mesh,
    pub check: Report,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub size: [f64; 3],
    pub volume: f64,
    pub fits: bool,
    pub joints: Vec<usize>,
}

/// One printed pin (`{number, joint, tris, mesh, check}`).
#[derive(Clone, Debug)]
pub struct PinOut {
    pub number: usize,
    pub joint: usize,
    pub tris: Vec<Tri3>,
    pub mesh: Mesh,
    pub check: Report,
}

/// `splitForPrint`'s result.
#[derive(Clone, Debug)]
pub struct SplitResult {
    pub ok: bool,
    pub pieces: Vec<PieceOut>,
    pub pins: Vec<PinOut>,
    pub joints: Vec<JointOut>,
    pub planes: Vec<CutPlane>,
    pub counts: Option<[i64; 3]>,
    pub volume: f64,
    pub size: [f64; 3],
    pub notes: Vec<String>,
    pub opts: SplitOpts,
}

#[derive(Clone, Copy, Debug)]
struct LocalPlane {
    n: [f64; 3],
    d: f64,
}

#[derive(Clone, Copy, Debug)]
struct OtherPlane {
    j: usize,
    n: [f64; 3],
    d: f64,
    sin: f64,
}

struct Cell {
    m: Manifold,
    sign: Vec<i8>,
}

struct PieceBuild {
    m: Manifold,
    sign: Vec<i8>,
    t: TriMesh,
    bb: BBox,
    number: usize,
    adds: Vec<Manifold>,
    cuts: Vec<Manifold>,
    joints: Vec<usize>,
}

struct Region {
    reg: Vec<usize>,
    s: Rc<SectionSample>,
    basis: PlaneBasis,
    n: [f64; 3],
    d: f64,
    others: Vec<OtherPlane>,
    sign: Vec<i8>,
    pa: usize,
    pb: usize,
    dpl: Vec<f64>,
}

struct JointBuild {
    id: usize,
    a: usize,
    b: usize,
    label: String,
    plane: usize,
    area: f64,
    regions: Vec<Region>,
    connectors: Vec<ConnectorOut>,
    labels: Vec<LabelOut>,
    notes: Vec<String>,
}

impl Region {
    fn at(&self, i: usize, jj: usize) -> [f64; 3] {
        let u = self.s.u0 + (i as f64 + 0.5) * self.s.step;
        let v = self.s.v0 + (jj as f64 + 0.5) * self.s.step;
        let base = [self.n[0] * self.d, self.n[1] * self.d, self.n[2] * self.d];
        add(add(base, self.basis.u, u), self.basis.v, v)
    }
    fn xy_of(&self, id: usize) -> (usize, usize) {
        let i = id % self.s.nu;
        (i, (id - i) / self.s.nu)
    }
    fn at_id(&self, id: usize) -> [f64; 3] {
        let (i, jj) = self.xy_of(id);
        self.at(i, jj)
    }
    fn d_pl(&self, id: usize) -> f64 {
        self.dpl.get(id).copied().unwrap_or(0.0)
    }
}

/// `fits3d(x, n, others, sign, lat, dA, dB)`: is the connector axis at `x` inside the model with wall all round
/// along its depth, and clear of every other cut plane?
#[allow(clippy::too_many_arguments)]
fn fits_3d(t0: &TriMesh, x: [f64; 3], n: [f64; 3], others: &[OtherPlane], sign: &[i8], lat: f64, d_a: f64, d_b: f64, d_max: f64) -> bool {
    let need = lat;
    let ok = |q: [f64; 3]| -> bool {
        if !inside_t(t0, q) {
            return false;
        }
        if nearest_dist(t0, q[0], q[1], q[2], need) < need {
            return false;
        }
        for p in others {
            let s = f64::from(sign.get(p.j).copied().unwrap_or(0));
            if s * (dot(p.n, q) - p.d) < need + d_max {
                return false;
            }
        }
        true
    };
    let step_t = 0.75;
    for (dir, depth) in [(1.0, d_b), (-1.0, d_a)] {
        if depth == 0.0 || depth.is_nan() {
            continue;
        }
        let mut tt = 0.1f64.min(depth);
        loop {
            if !ok(add(x, n, dir * tt)) {
                return false;
            }
            if tt >= depth {
                break;
            }
            tt = depth.min(tt + step_t);
        }
    }
    // the face itself: the axis point a hair inside each side
    ok(add(x, n, 0.05)) && ok(add(x, n, -0.05))
}

fn push_off(offs: &mut Vec<f64>, v: f64) {
    if !offs.contains(&v) {
        offs.push(v);
    }
}

/// `splitForPrint(M, tris, opts)`: cut a model into pieces that fit a printer, with connectors and part numbers.
/// See [`SplitResult`]; an open mesh, an empty triangle list, a bed with no grid and slanting teeth are errors.
#[allow(clippy::too_many_lines)]
pub fn split_for_print(tris: &[Tri3], o: &SplitOpts) -> Res<SplitResult> {
    if tris.is_empty() {
        return Err(Error::Msg("empty".into()));
    }
    let bb = bbox(tris);
    let (lo, hi) = (bb.lo, bb.hi);
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let org = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
    let spec = conn_spec(o);
    let male_extra = match spec {
        Some(s) => match s.kind {
            Connector::Peg => o.peg_l,
            Connector::Key => o.key_l,
            Connector::Dovetail => o.dovetail_h,
            Connector::Jigsaw => s.len,
            Connector::Teeth => s.half + o.clearance,
            _ => 0.0,
        },
        None => 0.0,
    };
    let mut counts: Option<[i64; 3]> = None;
    let planes: Vec<CutPlane> = if let Some(pl) = o.planes.as_ref().filter(|p| !p.is_empty()) {
        pl.iter()
            .map(|p| {
                let n = norm(p.n);
                let l = p.n[0].hypot(p.n[1]).hypot(p.n[2]);
                let l = if l != 0.0 { l } else { 1.0 };
                let axis = (0..3).max_by(|&a, &b| p.n[a].abs().partial_cmp(&p.n[b].abs()).unwrap_or(Ordering::Equal)).unwrap_or(0);
                CutPlane { n, d: p.d / l, axis }
            })
            .collect()
    } else if let Some(bed) = o.bed {
        let Some(g) = grid_for_bed(size, bed, male_extra, 32) else {
            return Err(Error::Msg("bed".into()));
        };
        counts = Some(g.counts);
        grid_planes(lo, hi, g.counts)
    } else {
        Vec::new()
    };
    let slant = |p: &CutPlane| p.n[0].abs().max(p.n[1].abs()).max(p.n[2].abs()) < 1.0 - 1e-9;
    if matches!(spec.map(|s| s.kind), Some(Connector::Teeth)) && planes.iter().any(slant) {
        return Err(Error::Msg("teeth-slant".into()));
    }
    if matches!(o.connector, Connector::Jigsaw | Connector::Teeth) {
        return Err(Error::Msg("print-split: the jigsaw and teeth connectors are not ported yet (slice 3/3)".into()));
    }
    // planes in local coordinates
    let lp: Vec<LocalPlane> = planes.iter().map(|p| LocalPlane { n: p.n, d: p.d - dot(p.n, org) }).collect();
    let l_tris: Vec<Tri3> = tris.iter().map(|t| t.map(|p| [p[0] - org[0], p[1] - org[1], p[2] - org[2]])).collect();

    // 1. cut: cells with their side of each plane
    let om = to_manifold(tris, org)?;
    let volume = om.volume();
    let mut cells: Vec<Cell> = vec![Cell { m: om.clone(), sign: Vec::new() }];
    for p in &lp {
        let mut next: Vec<Cell> = Vec::new();
        for c in cells {
            let (above, below) = c.m.split_by_plane(p.n, p.d);
            if !above.is_empty() && above.volume() > 1e-9 {
                let mut sign = c.sign.clone();
                sign.push(1);
                next.push(Cell { m: above, sign });
            }
            if !below.is_empty() && below.volume() > 1e-9 {
                let mut sign = c.sign.clone();
                sign.push(-1);
                next.push(Cell { m: below, sign });
            }
        }
        cells = next;
    }

    // 2. pieces: each cell's parts, numbered bottom layer first, then front to back, left to right
    let mut pieces: Vec<PieceBuild> = Vec::new();
    for c in &cells {
        let parts = c.m.decompose();
        for m in parts {
            let lm = local_mesh(&m);
            let t = local_tri_mesh(&lm);
            let bb = bbox(&world_tris(&lm, [0.0, 0.0, 0.0]));
            pieces.push(PieceBuild { m, sign: c.sign.clone(), t, bb, number: 0, adds: Vec::new(), cuts: Vec::new(), joints: Vec::new() });
        }
    }
    let r1 = |x: f64| cc_m3d::js::round(x * 10.0) / 10.0;
    pieces.sort_by(|a, b| {
        let k = |v: f64, w: f64| {
            let d = v - w;
            if d != 0.0 && !d.is_nan() { d.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { Ordering::Equal }
        };
        k(r1(a.bb.lo[2]), r1(b.bb.lo[2])).then_with(|| k(r1(a.bb.lo[1]), r1(b.bb.lo[1]))).then_with(|| k(r1(a.bb.lo[0]), r1(b.bb.lo[0])))
    });
    for (i, p) in pieces.iter_mut().enumerate() {
        p.number = i + 1;
    }
    let t0_tris: Vec<Tri> = l_tris.iter().map(|p| Tri { p: *p, color: None }).collect();
    let t0_mesh = weld(&mesh_from_triangles(&t0_tris), 1e-6);
    let t0 = tri_mesh(&t0_mesh);

    // 3. joints: for each plane, the touching areas between the pieces either side
    let mut joints: Vec<JointBuild> = Vec::new();
    let mut pins: Vec<(Manifold, usize)> = Vec::new();
    let d_max = spec.map(|s| s.depth_a.max(s.depth_b)).unwrap_or(0.0);
    for k in 0..lp.len() {
        let LocalPlane { n, d } = lp[k];
        let basis = plane_basis(n);
        // the grid is finer when the plane is shared by several cells (a bed grid), up to 512 across
        let across = counts.map(|c| c[0].max(c[1]).max(c[2])).unwrap_or(1) as f64;
        let Some(section) = sample_section(&section_segments(&l_tris, n, d, &basis), (o.samples * across).min(512.0)) else {
            continue;
        };
        let mut others: Vec<OtherPlane> = Vec::new();
        for (j, q) in lp.iter().enumerate() {
            if j != k {
                let c = dot(q.n, n);
                let sin = (1.0 - c * c).max(0.0).sqrt();
                others.push(OtherPlane { j, n: q.n, d: q.d, sin: if sin < 1e-6 { 0.0 } else { sin } });
            }
        }
        let s = Rc::new(section);
        let at = |i: usize, jj: usize| -> [f64; 3] {
            let u = s.u0 + (i as f64 + 0.5) * s.step;
            let v = s.v0 + (jj as f64 + 0.5) * s.step;
            let base = [n[0] * d, n[1] * d, n[2] * d];
            add(add(base, basis.u, u), basis.v, v)
        };
        // the cell pairs across this plane: same side of every other plane
        let mut seen_keys: Vec<String> = Vec::new();
        let mut sides: Vec<Vec<i8>> = Vec::new();
        for c in &cells {
            let mut sg = c.sign.clone();
            if k < sg.len() {
                sg[k] = 0;
            }
            let key: String =
                sg.iter().enumerate().map(|(j, &v)| if j == k { "*".to_string() } else { v.to_string() }).collect::<Vec<_>>().join(",");
            if !seen_keys.contains(&key) {
                seen_keys.push(key);
                sides.push(sg);
            }
        }
        for sign in sides {
            let n_cells = s.nu * s.nv;
            let mut valid = vec![0u8; n_cells];
            let mut d_pl = vec![0.0f64; n_cells];
            for jj in 0..s.nv {
                for i in 0..s.nu {
                    let id = jj * s.nu + i;
                    if s.inside.get(id).copied().unwrap_or(0) == 0 {
                        continue;
                    }
                    let x = at(i, jj);
                    let mut ok = true;
                    let mut dp = f64::INFINITY;
                    for q in &others {
                        let sv = f64::from(sign.get(q.j).copied().unwrap_or(0)) * (dot(q.n, x) - q.d);
                        if sv <= 0.0 {
                            ok = false;
                            break;
                        }
                        if q.sin != 0.0 {
                            dp = dp.min(sv / q.sin);
                        }
                    }
                    if ok {
                        if let Some(slot) = valid.get_mut(id) {
                            *slot = 1;
                        }
                        if let Some(slot) = d_pl.get_mut(id) {
                            *slot = dp;
                        }
                    }
                }
            }
            // connected regions
            let mut seen = vec![0u8; n_cells];
            for s0 in 0..n_cells {
                if valid.get(s0).copied().unwrap_or(0) == 0 || seen.get(s0).copied().unwrap_or(0) != 0 {
                    continue;
                }
                let mut reg: Vec<usize> = vec![s0];
                seen[s0] = 1;
                let mut h = 0usize;
                while h < reg.len() {
                    let id = reg[h];
                    h += 1;
                    let i = id % s.nu;
                    let jj = (id - i) / s.nu;
                    for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                        let a = i as i64 + di;
                        let b = jj as i64 + dj;
                        if a < 0 || b < 0 || a >= s.nu as i64 || b >= s.nv as i64 {
                            continue;
                        }
                        let nid = b as usize * s.nu + a as usize;
                        if valid.get(nid).copied().unwrap_or(0) != 0 && seen.get(nid).copied().unwrap_or(0) == 0 {
                            seen[nid] = 1;
                            reg.push(nid);
                        }
                    }
                }
                // which pieces touch here: probe just either side of the most-inside sample
                let mut probe = reg[0];
                for &id in &reg {
                    if s.dist.get(id).copied().unwrap_or(0.0) > s.dist.get(probe).copied().unwrap_or(0.0) {
                        probe = id;
                    }
                }
                let px = at(probe % s.nu, (probe - probe % s.nu) / s.nu);
                let eps = 0.05f64.min(s.step / 4.0);
                let below = add(px, n, -eps);
                let above = add(px, n, eps);
                let same = |p: &PieceBuild, want: i8| -> bool {
                    p.sign.get(k).copied() == Some(want)
                        && p.sign.iter().enumerate().all(|(j, &sv)| j == k || sv == sign.get(j).copied().unwrap_or(0))
                };
                let pa = pieces.iter().position(|p| same(p, -1) && inside_t(&p.t, below));
                let pb = pieces.iter().position(|p| same(p, 1) && inside_t(&p.t, above));
                let (Some(pa), Some(pb)) = (pa, pb) else { continue };
                let jkey = format!("{}-{}", pieces[pa].number, pieces[pb].number);
                let ji = match joints.iter().position(|j| j.label == jkey) {
                    Some(ji) => ji,
                    None => {
                        let id = joints.len() + 1;
                        let a = pieces[pa].number;
                        let b = pieces[pb].number;
                        joints.push(JointBuild {
                            id,
                            a,
                            b,
                            label: jkey.clone(),
                            plane: k,
                            area: 0.0,
                            regions: Vec::new(),
                            connectors: Vec::new(),
                            labels: Vec::new(),
                            notes: Vec::new(),
                        });
                        if let Some(ja) = pieces.get_mut(pa) {
                            ja.joints.push(id);
                        }
                        if let Some(jb) = pieces.get_mut(pb) {
                            jb.joints.push(id);
                        }
                        joints.len() - 1
                    }
                };
                if let Some(j) = joints.get_mut(ji) {
                    j.area += reg.len() as f64 * s.step * s.step;
                    j.regions.push(Region {
                        reg,
                        s: Rc::clone(&s),
                        basis,
                        n,
                        d,
                        others: others.clone(),
                        sign: sign.clone(),
                        pa,
                        pb,
                        dpl: d_pl.clone(),
                    });
                }
            }
        }
    }

    // 4. connectors and numbers per joint
    for joint in &mut joints {
        let label = joint.label.clone();
        let joint_id = joint.id;
        let placed: Option<Vec<[f64; 3]>> = o
            .place
            .as_ref()
            .and_then(|m| m.get(&label))
            .map(|pts| pts.iter().map(|p| [p[0] - org[0], p[1] - org[1], p[2] - org[2]]).collect());
        let mut regions = std::mem::take(&mut joint.regions);
        regions.sort_by_key(|r| std::cmp::Reverse(r.reg.len()));
        let mut connectors: Vec<ConnectorOut> = Vec::new();
        let mut labels: Vec<LabelOut> = Vec::new();
        let mut notes: Vec<String> = Vec::new();
        for r in &regions {
            let mut occupied: Vec<Occupied> = Vec::new();
            if let Some(spec) = spec {
                let lat = spec.lateral;
                let q_good: Vec<usize> = r.reg.iter().copied().filter(|&id| s_at(&r.s, id) >= lat && r.d_pl(id) >= lat + d_max).collect();
                let mut picks: Vec<(usize, [f64; 3], Option<DovetailRun>)> = Vec::new();
                if let Some(pl) = placed.as_ref() {
                    for p in pl {
                        let x = add(*p, r.n, -(dot(r.n, *p) - r.d));
                        let u = dot(x, r.basis.u);
                        let v = dot(x, r.basis.v);
                        let i = ((u - r.s.u0) / r.s.step).floor();
                        let jj = ((v - r.s.v0) / r.s.step).floor();
                        if i < 0.0 || jj < 0.0 || i >= r.s.nu as f64 || jj >= r.s.nv as f64 {
                            continue;
                        }
                        let id = jj as usize * r.s.nu + i as usize;
                        if !r.reg.contains(&id) {
                            continue;
                        }
                        if fits_3d(&t0, x, r.n, &r.others, &r.sign, lat, spec.depth_a, spec.depth_b, d_max) {
                            picks.push((id, x, None));
                        } else {
                            notes.push("placed-misfit".into());
                        }
                    }
                } else if !q_good.is_empty() {
                    if spec.kind == Connector::Dovetail {
                        let room = |id: usize| -> f64 { s_at(&r.s, id).min(r.d_pl(id) - d_max) };
                        let mut order = q_good.clone();
                        order.sort_by(|&p, &qq| {
                            let d = room(qq) - room(p);
                            if d != 0.0 && !d.is_nan() { d.partial_cmp(&0.0).unwrap_or(Ordering::Equal) } else { Ordering::Equal }
                        });
                        for &id in order.iter().take(200) {
                            let Some(strip) = dovetail_run(&r.s, &r.reg, &r.dpl, id, &spec, o.wall, d_max) else { continue };
                            let x = r.at_id(id);
                            if !fits_3d(&t0, x, r.n, &r.others, &r.sign, lat, 0.0, spec.depth_b, d_max) {
                                continue;
                            }
                            picks.push((id, x, Some(strip)));
                            break;
                        }
                    } else {
                        let kk = 1usize.max((o.per_face as i32).max(1) as usize);
                        let ids = spread_picks(
                            &q_good,
                            &r.s,
                            |id| s_at(&r.s, id).min(r.d_pl(id) - d_max),
                            kk,
                            lat,
                            |id| fits_3d(&t0, r.at_id(id), r.n, &r.others, &r.sign, lat, spec.depth_a, spec.depth_b, d_max),
                        );
                        for id in ids {
                            picks.push((id, r.at_id(id), None));
                        }
                    }
                }
                if picks.is_empty() && connectors.is_empty() {
                    notes.push("small".into());
                }
                for (id, x, strip) in picks {
                    let _ = id;
                    let dir_u = strip.map(|s| s.along_u);
                    let len = strip.map(|s| s.len).unwrap_or([0.0, 0.0]);
                    let ax = match dir_u {
                        Some(true) => r.basis.u,
                        Some(false) => r.basis.v,
                        None => r.basis.u,
                    };
                    let ay = match dir_u {
                        Some(true) => r.basis.v,
                        Some(false) => [-r.basis.u[0], -r.basis.u[1], -r.basis.u[2]],
                        None => r.basis.v,
                    };
                    let f = frame_mat(x, ax, ay, r.n);
                    let sol = conn_solids(o, &spec, len);
                    let tf = |m: Option<Manifold>| -> Option<Manifold> { m.map(|m| m.transform_mat4(&f)) };
                    let male = tf(sol.male);
                    let hole_b = tf(sol.hole_b);
                    let hole_a = tf(sol.hole_a);
                    // a dovetail's tongue is clipped to the model's own shape, so it never sticks out of it
                    if let Some(male) = male {
                        let m = if spec.kind == Connector::Dovetail { male.intersect(&om) } else { male };
                        if let Some(p) = pieces.get_mut(r.pa) {
                            p.adds.push(m);
                        }
                    }
                    if let (Some(hb), Some(p)) = (hole_b, pieces.get_mut(r.pb)) {
                        p.cuts.push(hb);
                    }
                    if let (Some(ha), Some(p)) = (hole_a, pieces.get_mut(r.pa)) {
                        p.cuts.push(ha);
                    }
                    if let Some(pin) = sol.pin {
                        pins.push((pin, joint_id));
                    }
                    let dir = dir_u.map(|u| if u { r.basis.u } else { r.basis.v });
                    connectors.push(ConnectorOut {
                        kind: spec.kind,
                        at: add(x, org, 1.0),
                        n: r.n,
                        dir,
                        open: strip.map(|s| s.open),
                        shape: None,
                        count: None,
                        w: None,
                        depth: None,
                        lines: Vec::new(),
                    });
                    let (x, dir, radius) = match strip {
                        Some(_) => (x, Some(if dir_u == Some(true) { r.basis.u } else { r.basis.v }), spec.lateral),
                        None => (x, None, spec.lateral),
                    };
                    occupied.push(Occupied { x, dir, r: radius });
                }
            }
            // the number, on both faces, where it fits clear of the connectors
            if o.numbers && labels.is_empty() {
                let mut done = false;
                let mut h = o.text_h;
                while h >= o.text_min - 1e-9 && !done {
                    let (bw, bh) = text_box(&label, h);
                    let half = bw.hypot(bh) / 2.0;
                    let mut best: Option<usize> = None;
                    for &id in &r.reg {
                        if s_at(&r.s, id) < half + 0.5 || r.d_pl(id) < half + d_max + o.wall {
                            continue;
                        }
                        let x = r.at_id(id);
                        if occupied.iter().any(|c| clear_of(c, x) < c.r + half + 1.0) {
                            continue;
                        }
                        match best {
                            None => best = Some(id),
                            Some(b) => {
                                let a = s_at(&r.s, id).min(r.d_pl(id));
                                let c = s_at(&r.s, b).min(r.d_pl(b));
                                if a > c {
                                    best = Some(id);
                                }
                            }
                        }
                    }
                    if let Some(best) = best {
                        let x = r.at_id(best);
                        let z_a = [-o.text_depth, 0.5];
                        let t_a = text_solid(&label, h, z_a[0], z_a[1]);
                        let t_b = text_solid(&label, h, z_a[0], z_a[1]);
                        if let Some(t_a) = t_a {
                            let m = t_a.transform_mat4(&frame_mat(x, r.basis.u, r.basis.v, r.n));
                            if let Some(p) = pieces.get_mut(r.pa) {
                                p.cuts.push(m);
                            }
                        }
                        if let Some(t_b) = t_b {
                            let negu = [-r.basis.u[0], -r.basis.u[1], -r.basis.u[2]];
                            let negn = [-r.n[0], -r.n[1], -r.n[2]];
                            let m = t_b.transform_mat4(&frame_mat(x, negu, r.basis.v, negn));
                            if let Some(p) = pieces.get_mut(r.pb) {
                                p.cuts.push(m);
                            }
                        }
                        labels.push(LabelOut { at: add(x, org, 1.0), h });
                        done = true;
                    } else {
                        h -= 0.5;
                    }
                }
                if !done {
                    notes.push("no-label".into());
                }
            }
        }
        joint.connectors = connectors;
        joint.labels = labels;
        joint.notes = notes;
    }

    // 5. build each piece, back in world coordinates, and check it. manifold hands back 32-bit corners, so a flat side
    // on a slanting plane comes back a few µm out of flat and the print check's strict test sees its triangles
    // crossing: every corner within SNAP of a plane the split made (each cut and its connector and number depths)
    // goes back onto it
    let mut offs: Vec<f64> = vec![0.0];
    if o.numbers {
        push_off(&mut offs, -o.text_depth);
        push_off(&mut offs, o.text_depth);
    }
    if let Some(spec) = spec {
        let c = o.clearance;
        for v in [spec.depth_b, -spec.depth_a, male_extra, o.peg_l - 0.5f64.min(o.peg_d / 6.0), o.dovetail_h + c] {
            if v != 0.0 && !v.is_nan() {
                push_off(&mut offs, v);
            }
        }
    }
    let mut snaps: Vec<([f64; 3], f64)> = Vec::new();
    for p in &lp {
        if p.n[0].abs().max(p.n[1].abs()).max(p.n[2].abs()) < 1.0 - 1e-12 {
            for &v in &offs {
                snaps.push((p.n, p.d + v));
            }
        }
    }
    let snap_positions = |lm: &mut LocalMesh| {
        if snaps.is_empty() {
            return;
        }
        for i in (0..lm.positions.len()).step_by(3) {
            for q in &snaps {
                let (nx, ny, nz) = (q.0[0], q.0[1], q.0[2]);
                if let (Some(px), Some(py), Some(pz)) =
                    (lm.positions.get(i).copied(), lm.positions.get(i + 1).copied(), lm.positions.get(i + 2).copied())
                {
                    let s = nx * px + ny * py + nz * pz - q.1;
                    if s != 0.0 && !s.is_nan() && s.abs() < SNAP {
                        lm.positions[i] = px - nx * s;
                        lm.positions[i + 1] = py - ny * s;
                        lm.positions[i + 2] = pz - nz * s;
                    }
                }
            }
        }
    };
    let check_opts = CheckOpts { bed: o.bed, ..CheckOpts::default() };
    let mut out_pieces: Vec<PieceOut> = Vec::new();
    for p in pieces {
        let PieceBuild { mut m, adds, cuts, joints: pj, number, .. } = p;
        if !adds.is_empty() {
            let mut list = Vec::with_capacity(adds.len() + 1);
            list.push(m);
            list.extend(adds);
            m = Manifold::union(&list);
        }
        if !cuts.is_empty() {
            let u = Manifold::union(&cuts);
            m = m.subtract(&u);
        }
        // (the reference then calls m.simplify(SIMPLIFY); cc-manifold has no Manifold::Simplify yet — docs/gaps.md)
        let mut lm = local_mesh(&m);
        snap_positions(&mut lm);
        let wt = world_tris(&lm, org);
        let tri_list: Vec<Tri> = wt.iter().map(|p| Tri { p: *p, color: None }).collect();
        let mesh = weld(&mesh_from_triangles(&tri_list), 1e-4);
        let check = print_check(&mesh, &check_opts);
        let bb = bbox(&wt);
        let fits = o.bed.map(|b| orient_perm(bb.lo, bb.hi, b).is_some()).unwrap_or(true);
        out_pieces.push(PieceOut {
            number,
            tris: wt,
            mesh,
            check,
            lo: bb.lo,
            hi: bb.hi,
            size: [bb.hi[0] - bb.lo[0], bb.hi[1] - bb.lo[1], bb.hi[2] - bb.lo[2]],
            volume: m.volume(),
            fits,
            joints: pj,
        });
    }
    let mut out_pins: Vec<PinOut> = Vec::new();
    for (i, (man, joint)) in pins.iter().enumerate() {
        let lm = local_mesh(man);
        let wt = world_tris(&lm, org);
        let tri_list: Vec<Tri> = wt.iter().map(|p| Tri { p: *p, color: None }).collect();
        let mesh = weld(&mesh_from_triangles(&tri_list), 1e-4);
        let check = print_check(&mesh, &CheckOpts::default());
        out_pins.push(PinOut { number: i + 1, joint: *joint, tris: wt, mesh, check });
    }
    let ok = out_pieces.iter().all(|p| p.check.ok) && out_pins.iter().all(|p| p.check.ok);
    // dovetails slide sideways: with cuts in more than one direction a piece may be held by two slides at once
    let mut notes: Vec<String> = Vec::new();
    if spec.map(|s| s.kind) == Some(Connector::Dovetail) && lp.iter().any(|p| lp.iter().any(|q| dot(p.n, q.n).abs() < 0.999)) {
        notes.push("dovetail-directions".into());
    }
    let out_joints: Vec<JointOut> = joints
        .into_iter()
        .map(|j| JointOut {
            id: j.id,
            a: j.a,
            b: j.b,
            label: j.label,
            plane: j.plane,
            area: j.area,
            connectors: j.connectors,
            labels: j.labels,
            notes: j.notes,
        })
        .collect();
    Ok(SplitResult { ok, pieces: out_pieces, pins: out_pins, joints: out_joints, planes, counts, volume, size, notes, opts: o.clone() })
}

#[inline]
fn s_at(s: &SectionSample, id: usize) -> f64 {
    s.dist.get(id).copied().unwrap_or(0.0)
}
