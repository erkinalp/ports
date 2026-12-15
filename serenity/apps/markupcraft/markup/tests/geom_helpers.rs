//! The shared vector and plane-geometry helpers (`geom-vec.js`, `geom2d.js`) against the JS modules' own answers (run
//! under node): the ray cast and its edge answers, the shoelace areas, the vector one-liners and the affine product.

use cc_markup::geom2d::*;
use cc_markup::geomvec::*;

#[test]
fn the_plane_helpers() {
    let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let pip = [
        point_in_polygon(5.0, 5.0, &sq),
        point_in_polygon(15.0, 5.0, &sq),
        point_in_polygon(0.0, 5.0, &sq),
        point_in_polygon(5.0, 0.0, &sq),
        point_in_polygon(10.0, 5.0, &sq),
        point_in_polygon(5.0, 10.0, &sq),
        point_in_polygon(5.0, 5.0, &[]),
    ];
    assert_eq!(pip, [true, false, true, true, false, false, false]);
    let ring_hits = [point_in_ring(5.0, 5.0, &ring), point_in_ring(15.0, 5.0, &ring), point_in_ring(0.0, 5.0, &ring)];
    assert_eq!(ring_hits, [true, false, true]);
    assert_eq!(signed_area(&sq), 100.0);
    assert_eq!(ring_area(&ring), 100.0);
    assert_eq!(ring_area(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]), 50.0);
    assert_eq!(signed_area(&[(0.0, 0.0), (0.0, 9.0), (9.0, 0.0)]), -40.5);
}

#[test]
fn the_vector_helpers() {
    assert_eq!(dot3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
    assert_eq!(cross3([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [-3.0, 6.0, -3.0]);
    assert_eq!(len3([2.0, 3.0, 6.0]), 7.0);
    assert!((dist3([1.0, 1.0, 1.0], [2.0, 3.0, 5.0]) - 4.58257569495584).abs() < 1e-12);
    assert_eq!(lerp3([0.0, 0.0, 0.0], [10.0, 20.0, 30.0], 0.25), [2.5, 5.0, 7.5]);
    assert_eq!(unit3([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
    assert_eq!(unit3([3.0, 0.0, 4.0]), [0.6, 0.0, 0.8]);
    assert_eq!(unit2([0.0, 0.0]), [1.0, 0.0]);
    assert_eq!(unit2([3.0, 4.0]), [0.6, 0.8]);
    assert_eq!(mid2([1.0, 3.0], [5.0, 7.0]), [3.0, 5.0]);
    assert_eq!(cross2([1.0, 2.0], [3.0, 4.0]), -2.0);
    assert_eq!(affine_mul([2.0, 0.0, 0.0, 2.0, 5.0, 5.0], [1.0, 0.0, 0.0, 1.0, 3.0, 4.0]), [2.0, 0.0, 0.0, 2.0, 11.0, 13.0]);
    assert_eq!(dot2([1.0, 2.0], [3.0, 4.0]), 11.0);
    assert_eq!(scale3([1.0, 2.0, 3.0], 2.0), [2.0, 4.0, 6.0]);
    assert_eq!(scale2([1.0, 2.0], 3.0), [3.0, 6.0]);
}
