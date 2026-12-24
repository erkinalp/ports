//! `CrossSection::offset` (Clipper2's `ClipperOffset` for closed paths) against the manifold-3d 3.5.4 wasm (Node v26):
//! a square and an L with Miter joins, and the jigsaw tab's union (a neck rectangle and a 64-gon circle) grown by the
//! clearance as `jigsawSolids` uses it.

use cc_manifold::{CrossSection, FillRule, JoinType};

#[test]
fn offset_matches_manifold_wasm() {
    let sq = CrossSection::new(&[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]], FillRule::NonZero);
    let o = sq.offset(1.0, JoinType::Miter, 2.0, 0);
    assert_eq!(o.to_polygons(), vec![vec![[11.0, 11.0], [-1.0, 11.0], [-1.0, -1.0], [11.0, -1.0]]]);
    let o = sq.offset(-1.0, JoinType::Miter, 4.0, 0);
    assert_eq!(o.to_polygons(), vec![vec![[9.0, 1.0], [9.0, 9.0], [1.0, 9.0], [1.0, 1.0]]]);
    let l = CrossSection::new(&[vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]]], FillRule::NonZero);
    let o = l.offset(1.0, JoinType::Miter, 4.0, 0);
    assert_eq!(o.to_polygons(), vec![vec![[11.0, 5.0], [5.0, 5.0], [5.0, 11.0], [-1.0, 11.0], [-1.0, -1.0], [11.0, -1.0]]]);
    // the jigsaw male: the union of the neck rectangle and the 64-gon circle, then grown by 0.2 with Miter limit 2
    let neck = vec![[-2.2, -0.5], [2.2, -0.5], [2.2, 8.4], [-2.2, 8.4]];
    let mut circle = Vec::new();
    for i in 0..64 {
        let a = 2.0 * std::f64::consts::PI * i as f64 / 64.0;
        circle.push([4.0 * a.cos(), 8.4 + 4.0 * a.sin()]);
    }
    let male = CrossSection::new(&[neck, circle], FillRule::NonZero);
    assert!((male.area() - 72.692_599_046_755_36).abs() < 1e-9);
    let grown = male.offset(0.2, JoinType::Miter, 2.0, 0);
    assert!((grown.area() - 80.029_185_021_227_5).abs() < 1e-9);
    assert_eq!(grown.num_vert(), 55);
    let poly = grown.to_polygons();
    assert_eq!(poly.len(), 1);
    assert_eq!(poly[0][0], [2.4, 4.956_925_35]);
    assert_eq!(*poly[0].last().unwrap(), [2.4, -0.7]);
}
