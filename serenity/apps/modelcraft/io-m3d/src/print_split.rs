//! print-split.js (0.8 SU.929) — Split for printing: the grid that fits a printer bed, the cut planes, the sampled
//! cut sections, connector specifications and the bed orientation of a piece.
//!
//! Ported from `modelcraft-v0.16.0/app/print-split.js` (0.14.0: `gridForBed`, `gridPlanes`).
//!
//! Slice 1/3 (MOC-001): `SPLIT_DEFAULTS`/`SplitOpts`, `CONNECTORS`, `teethSizes`, `jigsawSizes`, `connSpec`, the
//! plane basis and cut-section grid (`planeBasis`, `sectionSegments`, `sampleSection`), `bbox`, and the bed
//! orientation (`orientPerm`, `parityOf`, `orientForBed`).
//!
//! Open for slice 2/3: `splitForPrint` itself (manifold cuts by `splitByPlane`/`decompose`, the joint regions, the
//! piece build and print check), `connSolids`, `textSolid`, `spreadPicks`, `dovetailRun`, `teethProfile`,
//! `teethMake`, `sharedSlide`, `slideAxis`, `tabOutline`, `jigsawTry`/`jigsawPicks`/`jigsawSolids`, and the
//! assembly sheet and files (`assemblySheet`, `sheetRows`, `splitFiles`, `splitZip`). `splitForPrint` also needs
//! `print-geom.js` (`triMesh`, `rayNearest`, `nearestDist`), which is not ported.

#![allow(clippy::arithmetic_side_effects)]
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::print3d::Mesh;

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
    /// `place`: connector points per joint label, in world mm (slice 2/3). `None` = automatic spots.
    pub place: Option<BTreeMap<String, Vec<[f64; 3]>>>,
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
