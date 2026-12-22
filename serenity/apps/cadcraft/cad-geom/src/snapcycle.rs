//! snapcycle.js (CadCraft 0.16.0, MW.1108): the list Tab steps through, every snap candidate at the pointer, one per
//! kind and place, best first. Ported function for function.

/// At most this many candidates are listed.
pub const SNAP_CYCLE_MAX: usize = 24;

/// A snap candidate: its kind, where it is, its distance from the pointer and its priority (lower is better).
#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub d: f64,
    pub pr: f64,
}

/// `snapCandidates(list, r, max)`: `list` is already inside the aperture `r` (drawing units) and not masked. Two of the
/// same kind closer than a hundredth of `r` are one (the nearer to the pointer stays). Sorted by priority then
/// distance; at most `max` (the reference's default is [`SNAP_CYCLE_MAX`]).
pub fn snap_candidates(list: &[Cand], r: f64, max: usize) -> Vec<Cand> {
    let tol = r / 100.0;
    let mut sorted: Vec<&Cand> = list.iter().collect();
    // the reference's comparator is `a.pr - b.pr || a.d - b.d`: a zero or NaN priority difference falls to the distance
    sorted.sort_by(|a, b| {
        let p = a.pr - b.pr;
        let key = if p != 0.0 && !p.is_nan() { p } else { a.d - b.d };
        key.partial_cmp(&0.0).unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut out: Vec<Cand> = Vec::new();
    for c in sorted {
        if out.iter().any(|o| o.kind == c.kind && (o.x - c.x).hypot(o.y - c.y) < tol) {
            continue;
        }
        out.push(c.clone());
        if out.len() >= max {
            break;
        }
    }
    out
}

/// `snapCycleNext(i, n, dir)`: the next index when Tab (dir 1) or Shift+Tab (dir -1) steps from `i` among `n`; -1 when
/// there are none. Any `i` and `dir` are taken; the result is always in range.
pub fn snap_cycle_next(i: i64, n: usize, dir: i64) -> i64 {
    if n < 1 {
        return -1;
    }
    let n = i64::try_from(n).unwrap_or(i64::MAX);
    (i.saturating_add(dir) % n + n) % n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(kind: &str, x: f64, d: f64, pr: f64) -> Cand {
        Cand { kind: kind.into(), x, y: 0.0, d, pr }
    }

    // Expected values: the reference's own checks in tests/bin/test-cadcraft.mjs (at most 24, a near pair is one, Tab wraps).
    #[test]
    fn at_most_24_and_best_first() {
        let many: Vec<Cand> = (0..40).map(|i| c("end", f64::from(i) * 10.0, f64::from(i), 1.0)).collect();
        assert_eq!(snap_candidates(&many, 100.0, SNAP_CYCLE_MAX).len(), 24);
        let l = [c("mid", 0.0, 1.0, 2.0), c("end", 5.0, 3.0, 1.0), c("int", 9.0, 2.0, 1.0)];
        let kinds: Vec<_> = snap_candidates(&l, 100.0, SNAP_CYCLE_MAX).into_iter().map(|c| c.kind).collect();
        assert_eq!(kinds, ["int", "end", "mid"]);
    }

    #[test]
    fn two_of_a_kind_in_one_place_are_one() {
        let dup = [c("end", 0.0, 1.0, 1.0), c("end", 0.5, 2.0, 1.0), c("mid", 0.0, 1.0, 1.0)];
        let out = snap_candidates(&dup, 100.0, SNAP_CYCLE_MAX);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].d, 1.0, "the nearer stays");
        assert_eq!(snap_candidates(&[c("end", 0.0, 1.0, 1.0), c("end", 5.0, 2.0, 1.0)], 100.0, SNAP_CYCLE_MAX).len(), 2);
    }

    #[test]
    fn hostile_lists_do_not_break() {
        assert!(snap_candidates(&[], 100.0, SNAP_CYCLE_MAX).is_empty());
        assert_eq!(snap_candidates(&[c("end", f64::NAN, f64::NAN, f64::NAN)], f64::NAN, SNAP_CYCLE_MAX).len(), 1);
        assert_eq!(snap_candidates(&[c("end", 0.0, 1.0, 1.0)], 100.0, 0).len(), 1, "as the reference: it pushes, then stops");
    }

    #[test]
    fn tab_wraps_both_ways() {
        assert_eq!(snap_cycle_next(0, 4, 1), 1);
        assert_eq!(snap_cycle_next(3, 4, 1), 0);
        assert_eq!(snap_cycle_next(0, 4, -1), 3);
        assert_eq!(snap_cycle_next(-1, 4, 1), 0);
        assert_eq!(snap_cycle_next(0, 0, 1), -1);
        assert!((0..3).contains(&snap_cycle_next(i64::MAX, 3, 1)));
    }
}
