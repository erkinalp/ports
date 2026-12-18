//! Oracle from node with app/mesh/lasso-select.js at modelcraft-v0.14.0: thin + makeLoop + inLoop.

use cc_m3d::mesh_lasso::{in_loop, make_loop, thin};

#[test]
fn lasso_loop_oracle() {
    let pts = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.5, 0.5], [0.0, 0.0]];
    let t = thin(&pts, 2.0);
    assert_eq!(t, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.5, 0.5]], "JS thin drops the two corners within 2 px");
    let l = make_loop(&t).unwrap();
    assert_eq!((l.x0, l.y0, l.x1, l.y1), (0.0, 0.0, 10.0, 10.0));
    assert_eq!([in_loop(&l, 5.0, 5.0), in_loop(&l, 15.0, 5.0), in_loop(&l, 0.0, 0.0)], [true, false, true], "JS inside [true,false,true]");
    assert!(make_loop(&[[0.0, 0.0], [1.0, 1.0]]).is_none(), "fewer than 3 points: none");
}
