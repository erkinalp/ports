//! lumber-sizes.js (0.14 MW.247) — the common North American softwood sizes for the cut list. Data only. Ported from
//! `modelcraft-v0.14.0/app/lumber-sizes.js`: LUMBER (name, nominal inches nt and nw, dressed metres t and w),
//! LUMBER_TOL (1/32 inch in metres) and lumber_for (the named size whose dressed thickness and width are those).

use std::sync::OnceLock;

const INCH: f64 = 0.0254;
/// How far a measured side may be from the dressed one: 1/32 inch, in metres.
pub const LUMBER_TOL: f64 = INCH / 32.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Lumber {
    pub name: String,
    pub nt: i64,
    pub nw: i64,
    pub t: f64,
    pub w: f64,
}

fn thick(nt: i64) -> f64 {
    match nt {
        1 => 0.75,
        2 => 1.5,
        4 => 3.5,
        6 => 5.5,
        _ => f64::NAN,
    }
}
fn wide(nw: i64) -> f64 {
    match nw {
        2 => 1.5,
        3 => 2.5,
        4 => 3.5,
        6 => 5.5,
        8 => 7.25,
        10 => 9.25,
        12 => 11.25,
        _ => f64::NAN,
    }
}

/// Every named size: name, nominal inches (nt, nw), dressed metres (t, w).
pub fn lumber() -> &'static Vec<Lumber> {
    static LUMBER: OnceLock<Vec<Lumber>> = OnceLock::new();
    LUMBER.get_or_init(|| {
        const NAMES: [(i64, i64); 17] = [
            (1, 2),
            (1, 3),
            (1, 4),
            (1, 6),
            (1, 8),
            (1, 10),
            (1, 12),
            (2, 2),
            (2, 3),
            (2, 4),
            (2, 6),
            (2, 8),
            (2, 10),
            (2, 12),
            (4, 4),
            (4, 6),
            (6, 6),
        ];
        NAMES.iter().map(|&(nt, nw)| Lumber { name: format!("{nt}x{nw}"), nt, nw, t: thick(nt) * INCH, w: wide(nw) * INCH }).collect()
    })
}

/// The named size whose dressed thickness and width are those (metres), or None.
pub fn lumber_for(t: f64, w: f64, tol: f64) -> Option<Lumber> {
    lumber().iter().find(|l| (l.t - t).abs() <= tol + 1e-9 && (l.w - w).abs() <= tol + 1e-9).cloned()
}
