//! loopcut.js (0.12 DC.118): a ring around a cube, its cut plan at the middle, and the cut itself.

use cc_m3d::def::{Def, edge_between, f_add, v_add};
use cc_m3d::loopcut::{fractions_for, loop_cut, loop_plan, ratio_at_ray, ring_of};

fn cube() -> (Def, Vec<f64>) {
    let mut def = Def::new("root", "group", "");
    let pts = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
        [0.0, 1.0, 1.0],
    ];
    let ids: Vec<f64> = pts.iter().map(|p| v_add(&mut def, *p)).collect();
    let faces = [[0usize, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    for f in faces {
        let loop_: Vec<f64> = f.iter().map(|&i| ids[i]).collect();
        f_add(&mut def, vec![loop_], None, None, false);
    }
    (def, ids)
}

#[test]
fn loopcut_cube() {
    assert_eq!(fractions_for(1.0, None), vec![0.5]);
    assert_eq!(fractions_for(3.0, None), vec![0.25, 0.5, 0.75]);
    let (mut def, ids) = cube();
    let eid = edge_between(&mut def, ids[0], ids[1]).expect("the front bottom edge");
    let ring = ring_of(&def, eid);
    assert!(ring.closed, "the ring goes round the cube");
    assert_eq!(ring.steps.len(), 4, "four faces around the cube: {:?}", ring.steps.len());
    assert_eq!(ring.faces.len(), 4);
    assert_eq!(ring.edges.len(), 4);
    let plan = loop_plan(&def, eid, 1.0, None).unwrap();
    assert_eq!(plan.lines.len(), 4, "one line per ring face");
    assert_eq!(plan.ts, vec![0.5]);
    assert_eq!(loop_plan(&def, eid, 1.0, Some(0.0)).err(), Some("loop_place"));
    let before_v = def.verts.len();
    let before_f = def.faces.len();
    let cut = loop_cut(&mut def, eid, 1.0, None).unwrap();
    assert_eq!(cut.verts.len(), 4, "four corners added, one per ring edge");
    assert_eq!(def.verts.len(), before_v + 4);
    assert_eq!(cut.faces.len(), 8, "each of the four ring faces becomes two strips");
    assert_eq!(def.faces.len(), before_f + 4);
    assert_eq!(cut.edges.len(), 4, "four cross edges around the cut");
    // the cut corners lie at the middle of their ring edges
    for &v in &cut.verts {
        let p = def.verts.get(v).copied().unwrap();
        assert!(
            p.iter().all(|x| *x == 0.0 || *x == 0.5 || *x == 1.0) && p.iter().filter(|x| **x == 0.5).count() == 1,
            "a middle corner: {p:?}"
        );
    }
    // invalid cut ratios and a missing edge
    assert!(ring_of(&def, 1e9).faces.is_empty());
    // ratio at ray: the ray straight down the middle of a unit edge hits the middle
    let s = ratio_at_ray([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.25, 0.0, 1.0], [0.0, 0.0, -1.0]);
    assert!((s - 0.25).abs() < 1e-12, "ray ratio {s}");
}
