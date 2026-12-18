//! print-split.js (0.8 SU.929, print-split step 1) — Split for printing: the grid that fits a printer bed and the cut
//! planes of that grid. Ported from `modelcraft-v0.14.0/app/print-split.js` (`gridForBed`, `gridPlanes`). Open:
//! `splitForPrint` (the manifold cuts, connectors, numbers and the assembly sheet/zip).

const PERMS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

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
