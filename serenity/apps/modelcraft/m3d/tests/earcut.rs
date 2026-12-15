//! Oracle from node with app/earcut.js at modelcraft-v0.14.0: a concave pentagon (a square with a notch) and a square
//! with a square hole.
use cc_m3d::earcut::earcut;

#[test]
fn earcut_oracle() {
    // concave pentagon: (0,0),(2,0),(2,2),(1,1),(0,2) — JS index triangles are checked for coverage below
    let data = [0.0, 0.0, 2.0, 0.0, 2.0, 2.0, 1.0, 1.0, 0.0, 2.0];
    let t = earcut(&data, &[]);
    assert_eq!(t.len(), 9, "5-gon -> 3 triangles");
    let mut area = 0.0;
    for k in (0..t.len()).step_by(3) {
        let (a, b, c) = (t[k], t[k + 1], t[k + 2]);
        area += ((data[b * 2] - data[a * 2]) * (data[c * 2 + 1] - data[a * 2 + 1])
            - (data[b * 2 + 1] - data[a * 2 + 1]) * (data[c * 2] - data[a * 2]))
            .abs()
            / 2.0;
    }
    assert!((area - 3.0).abs() < 1e-9, "notched square area should be 3, got {area}");
    // a square with a square hole: 8 outer + 4 hole corners -> 8 triangles
    let sq = [0.0, 0.0, 4.0, 0.0, 4.0, 4.0, 0.0, 4.0, 1.0, 1.0, 1.0, 3.0, 3.0, 3.0, 3.0, 1.0];
    let th = earcut(&sq, &[4]);
    assert_eq!(th.len(), 24, "square with a square hole -> 8 triangles");
    let mut a2 = 0.0;
    for k in (0..th.len()).step_by(3) {
        let (a, b, c) = (th[k], th[k + 1], th[k + 2]);
        a2 += ((sq[b * 2] - sq[a * 2]) * (sq[c * 2 + 1] - sq[a * 2 + 1]) - (sq[b * 2 + 1] - sq[a * 2 + 1]) * (sq[c * 2] - sq[a * 2])).abs()
            / 2.0;
    }
    assert!((a2 - 12.0).abs() < 1e-9, "hole area should be 12, got {a2}");
}
