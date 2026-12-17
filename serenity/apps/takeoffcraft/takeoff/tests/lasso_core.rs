//! `lasso-core.js` against the JS module run under node: nextMode and the mode list, lassoMode, thin, pointInPoly,
//! segsCross (touching, collinear, tolerance), and lassoSelect over a fixed item set in window, crossing, fence and the
//! unknown-mode fallthrough.

use cc_takeoff::jv::stringify;
use cc_takeoff::lasso_core::*;
use serde_json::Value;

fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

fn pts(a: &[(f64, f64)]) -> Vec<Pt> {
    a.iter().map(|&(x, y)| Pt { x, y }).collect()
}

#[derive(Clone)]
struct Item {
    name: &'static str,
    b: Box2,
    segs: Vec<[f64; 4]>,
    filled: bool,
}

fn items() -> Vec<Item> {
    let b = |min_x: f64, min_y: f64, max_x: f64, max_y: f64| Box2 { min_x, min_y, max_x, max_y };
    vec![
        Item {
            name: "A",
            b: b(2.0, 2.0, 4.0, 4.0),
            segs: vec![[2.0, 2.0, 4.0, 2.0], [4.0, 2.0, 4.0, 4.0], [4.0, 4.0, 2.0, 4.0], [2.0, 4.0, 2.0, 2.0]],
            filled: false,
        },
        Item { name: "B", b: b(8.0, 8.0, 12.0, 8.0), segs: vec![[8.0, 8.0, 12.0, 8.0]], filled: false },
        Item { name: "C", b: b(20.0, 20.0, 25.0, 25.0), segs: vec![[20.0, 20.0, 25.0, 25.0]], filled: false },
        Item { name: "G", b: b(2.0, 2.0, 8.0, 8.0), segs: vec![], filled: false },
        Item { name: "H", b: b(2.0, 2.0, 8.0, 8.0), segs: vec![[5.0, 5.0, 15.0, 15.0]], filled: false },
        Item { name: "I", b: b(2.0, 2.0, 8.0, 8.0), segs: vec![[20.0, 20.0, 25.0, 25.0]], filled: false },
        Item { name: "J", b: b(0.0, 0.0, 5.0, 5.0), segs: vec![], filled: true },
        Item {
            name: "K",
            b: b(1.0, 1.0, 9.0, 9.0),
            segs: vec![[1.0, 1.0, 9.0, 1.0], [9.0, 1.0, 9.0, 9.0], [9.0, 9.0, 1.0, 9.0], [1.0, 9.0, 1.0, 1.0]],
            filled: true,
        },
        Item { name: "L", b: b(5.0, -5.0, 5.0, -1.0), segs: vec![[5.0, -5.0, 5.0, -1.0]], filled: false },
        Item {
            name: "M",
            b: b(0.0, 0.0, 10.0, 10.0),
            segs: vec![[0.0, 0.0, 10.0, 0.0], [10.0, 0.0, 10.0, 10.0], [10.0, 10.0, 0.0, 10.0], [0.0, 10.0, 0.0, 0.0]],
            filled: false,
        },
    ]
}

fn selected(list: &[Item], path: &[(f64, f64)], mode: &str, fill: bool) -> Vec<&'static str> {
    let p = pts(path);
    let idx = lasso_select(list, &p, mode, &|it: &Item| Some(it.b), &|it: &Item| it.segs.clone(), &|it: &Item| fill && it.filled);
    idx.into_iter().filter_map(|i| list.get(i).map(|it| it.name)).collect()
}

#[test]
fn the_modes_and_the_first_sideways_move() {
    assert_eq!(LASSO_MODES, ["window", "crossing", "fence"]);
    assert_eq!(["window", "crossing", "fence", "nope", ""].map(next_mode), ["crossing", "fence", "window", "window", "window"]);
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(5.0, 0.0), 6.0), None);
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(6.0, 0.0), 6.0), Some("window"));
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(-5.9, 3.0), 6.0), None);
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(-6.0, 3.0), 6.0), Some("crossing"));
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(0.0, 10.0), 6.0), None);
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(2.0, 0.0), 2.0), Some("window"));
    assert_eq!(lasso_mode(pt(0.0, 0.0), pt(-2.0, 0.0), 2.0), Some("crossing"));
    assert_eq!(lasso_mode(pt(5.0, 5.0), pt(5.0, 100.0), 0.0), Some("crossing"));
}

#[test]
fn the_thinned_path_keeps_the_ends() {
    let as_json = |v: &[Pt]| stringify(&serde_json::to_value(v.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()).unwrap_or(Value::Null));
    let want = |s: &str| stringify(&serde_json::from_str::<Value>(s).unwrap_or(Value::Null));
    assert_eq!(as_json(&thin(&[], 2.0)), want("[]"));
    assert_eq!(as_json(&thin(&[pt(0.0, 0.0)], 2.0)), want("[[0,0]]"));
    assert_eq!(
        as_json(&thin(&[pt(0.0, 0.0), pt(1.0, 0.0), pt(2.0, 0.0), pt(2.5, 0.0), pt(4.0, 0.0), pt(4.1, 0.0)], 2.0)),
        want("[[0,0],[2,0],[4,0],[4.1,0]]")
    );
    assert_eq!(as_json(&thin(&[pt(0.0, 0.0), pt(0.0, 0.0), pt(5.0, 5.0)], 2.0)), want("[[0,0],[5,5]]"));
    assert_eq!(as_json(&thin(&[pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 0.0)], 2.0)), want("[[0,0],[5,0]]"));
    assert_eq!(as_json(&thin(&[pt(0.0, 0.0), pt(3.0, 4.0), pt(3.0, 4.0)], 5.0)), want("[[0,0],[3,4]]"));
    assert_eq!(as_json(&thin(&[pt(0.0, 0.0), pt(0.5, 0.0), pt(10.0, 0.0)], 1.0)), want("[[0,0],[10,0]]"));
}

#[test]
fn the_point_in_the_lasso() {
    let sq = pts(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    let concave = pts(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (5.0, 5.0), (0.0, 10.0)]);
    let probes = [(5.0, 5.0), (0.0, 5.0), (10.0, 10.0), (11.0, 5.0), (-1.0, 1.0), (5.0, 5.0000001), (2.0, 8.0), (5.0, 2.0), (15.0, 15.0)];
    let sq_expected = [true, true, false, false, false, true, true, true, false];
    let concave_expected = [true, true, false, false, false, false, false, true, false];
    for (i, &(x, y)) in probes.iter().enumerate() {
        assert_eq!(point_in_poly(pt(x, y), &sq), sq_expected[i], "square probe {i}");
        assert_eq!(point_in_poly(pt(x, y), &concave), concave_expected[i], "concave probe {i}");
    }
    assert!(!point_in_poly(pt(1.0, 1.0), &[]));
    assert!(!point_in_poly(pt(1.0, 1.0), &[pt(1.0, 1.0)]));
}

#[test]
fn the_segments_cross() {
    let cases: [(f64, f64, f64, f64, f64, f64, f64, f64, bool); 11] = [
        (0.0, 0.0, 10.0, 0.0, 5.0, -5.0, 5.0, 5.0, true),
        (0.0, 0.0, 10.0, 0.0, 10.0, 0.0, 20.0, 0.0, true),
        (0.0, 0.0, 10.0, 0.0, 5.0, 0.0, 15.0, 0.0, true),
        (0.0, 0.0, 10.0, 0.0, 0.0, 1.0, 10.0, 1.0, false),
        (0.0, 0.0, 10.0, 0.0, 10.0, 1.0, 10.0, 10.0, false),
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, true),
        (0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, false),
        (0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 0.0, true),
        (0.0, 0.0, 10.0, 0.0, 11.0, 0.0, 20.0, 0.0, false),
        (0.0, 0.0, 1e-12, 0.0, -1e-12, 0.0, 1e-12, 0.0, true),
        (0.0, 0.0, 10.0, 0.0, 5.0, 1e-13, 5.0, -1.0, true),
    ];
    for (i, &(ax, ay, bx, by, cx, cy, dx, dy, want)) in cases.iter().enumerate() {
        assert_eq!(segs_cross(ax, ay, bx, by, cx, cy, dx, dy), want, "segment case {i}");
    }
}

#[test]
fn the_lasso_selects_in_each_mode() {
    let list = items();
    let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    assert_eq!(selected(&list, &sq, "window", true), ["A", "K"]);
    assert_eq!(selected(&list, &sq, "crossing", true), ["A", "B", "H", "J", "K", "M"]);
    assert_eq!(selected(&list, &sq, "fence", true), ["B", "H", "M"]);
    let diag = [(0.0, 0.0), (10.0, 10.0)];
    assert_eq!(selected(&list, &diag, "fence", true), ["A", "B", "H", "K", "M"]);
    assert_eq!(selected(&list, &diag, "crossing", true), Vec::<&str>::new());
    assert_eq!(selected(&list, &diag, "window", true), Vec::<&str>::new());
    assert_eq!(selected(&list, &[(0.0, 0.0)], "crossing", true), Vec::<&str>::new());
    assert_eq!(selected(&list, &[], "window", true), Vec::<&str>::new());
    let dup = [(0.0, 0.0), (0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
    assert_eq!(selected(&list, &dup, "window", true), ["A", "K"]);
    let offset = [(1.0, 1.0), (9.0, 1.0), (9.0, 9.0), (1.0, 9.0)];
    assert_eq!(selected(&list, &offset, "window", true), ["A"]);
    assert_eq!(selected(&list, &offset, "crossing", true), ["A", "B", "H", "J", "K"]);
    assert_eq!(selected(&list, &sq, "crossing", false), ["A", "B", "H", "K", "M"]);
    assert_eq!(selected(&list, &[(5.0, -10.0), (5.0, 0.0)], "fence", true), ["L", "M"]);
    assert_eq!(selected(&list, &[(6.0, -10.0), (6.0, 0.0)], "fence", true), ["M"]);
    let neg = [(-1.0, -1.0), (20.0, -1.0), (20.0, 20.0), (-1.0, 20.0)];
    assert_eq!(selected(&list, &neg, "window", true), ["A", "B", "H", "K", "M"]);
    assert_eq!(selected(&list, &neg, "crossing", true), ["A", "B", "C", "H", "I", "K", "L", "M"]);
    assert_eq!(selected(&list, &sq, "weird", true), ["A", "B", "H", "J", "K", "M"]);
}
