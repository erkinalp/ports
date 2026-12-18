//! Oracle from node with app/bvh.js at modelcraft-v0.14.0: three unit cubes, boxesOf pad 0.1, box/ray/walk queries.
use cc_m3d::bvh::{BoxTree, boxes_of};

#[test]
fn bvh_oracle() {
    let boxes = boxes_of(3, |i| vec![[i as f64, 0.0, 0.0], [i as f64 + 1.0, 1.0, 1.0]], 0.1);
    // JS boxes: [-0.1,-0.1,-0.1, 1.1,1.1,1.1], [0.9,...], [1.9,...,3.1,...]
    assert!(
        (boxes[0] + 0.1).abs() < 1e-12
            && (boxes[3] - 1.1).abs() < 1e-12
            && (boxes[12] - 1.9).abs() < 1e-12
            && (boxes[17] - 1.1).abs() < 1e-12,
        "JS boxes {boxes:?}"
    );
    let t = BoxTree::new(&boxes);
    assert_eq!(t.min, Some([-0.1, -0.1, -0.1]), "JS min");
    assert_eq!(t.max, Some([3.1, 1.1, 1.1]), "JS max");
    let mut hit = Vec::new();
    t.box_query([0.5, -1.0, -1.0], [2.5, 2.0, 2.0], |i| {
        hit.push(i);
        false
    });
    assert_eq!(hit, vec![0, 1, 2], "JS box [0,1,2]");
    let mut ray = Vec::new();
    t.ray([0.2, 0.5, 0.5], [1.0, 0.0, 0.0], 5.0, |i| {
        ray.push(i);
        false
    });
    assert_eq!(ray, vec![0, 1, 2], "JS ray [0,1,2]");
    let mut walk = Vec::new();
    t.walk(
        |lo, _hi| lo[0] > 1.5,
        |i| {
            walk.push(i);
            false
        },
    );
    assert_eq!(walk, Vec::<u32>::new(), "JS walk [] for lo.x>1.5");
    // a walk test that reaches the third item
    let mut w2 = Vec::new();
    t.box_query([2.5, 0.5, 0.5], [2.6, 0.6, 0.6], |i| {
        w2.push(i);
        false
    });
    assert_eq!(w2, vec![2], "only the third cube contains x=2.55");
}
