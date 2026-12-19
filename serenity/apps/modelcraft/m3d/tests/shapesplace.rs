//! Ported from `shapes-shelf-test.mjs`, lane 2 (0.14 MW.445 shapes-shelf-place.js).

use cc_m3d::shapeshelf::*;
use cc_m3d::shapesplace::*;
use std::collections::HashMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}
fn det(m: &[f64; 16]) -> f64 {
    m[0] * (m[5] * m[10] - m[9] * m[6]) - m[4] * (m[1] * m[10] - m[9] * m[2]) + m[8] * (m[1] * m[6] - m[5] * m[2])
}

#[test]
fn shapes_place_matrix_mesh_icons_and_typed_sizes() {
    let up = place_matrix([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], None);
    assert_eq!(up, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 2.0, 3.0, 1.0]);
    let wall = place_matrix([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], None);
    assert!(close(wall[8], 1.0, 1e-9));
    assert!(close(wall[0] * wall[8] + wall[1] * wall[9] + wall[2] * wall[10], 0.0, 1e-9));
    assert!(close(det(&wall), 1.0, 1e-9), "placing never mirrors a shape");
    assert!(close(det(&place_matrix([0.0, 0.0, 0.0], [0.3, -0.5, 0.8], None)), 1.0, 1e-9));

    let mut mesh_ok = true;
    let mut icons = true;
    for (id, _) in SHAPES {
        let sz = default_sizes(id).unwrap();
        let sol = make_shape(id, Some(&sz)).unwrap();
        let m = shape_mesh(&sol);
        if m.nf != sol.faces.len() {
            mesh_ok = false;
        }
        let f = icon_faces(&sol);
        if f.is_empty() || f.iter().any(|q| q.loop_.iter().any(|p| p[0] < -1e-9 || p[0] > 1.0 + 1e-9 || p[1] < -1e-9 || p[1] > 1.0 + 1e-9))
        {
            icons = false;
        }
    }
    assert!(mesh_ok, "every recipe makes a mesh with all its faces");
    assert!(icons, "every recipe has a picture of faces inside the unit square");

    let fields: HashMap<String, String> =
        [("radius", "0.25"), ("height", "abc"), ("nope", "1")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let parse = |t: &str, _p: &Param| -> Option<f64> { t.parse::<f64>().ok() };
    let (ts, errors) = typed_sizes("cylinder", &fields, &parse);
    let ts = ts.unwrap();
    assert_eq!(ts.get("radius").copied(), Some(0.25));
    assert_eq!(errors.join(","), "height");
    assert_eq!(ts.get("height").copied(), default_sizes("cylinder").unwrap().get("height").copied());
    let f2: HashMap<String, String> = [("radius", "1e9")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let (ts2, _) = typed_sizes("cylinder", &f2, &|t: &str, _p: &Param| -> Option<f64> { t.parse::<f64>().ok() });
    assert_eq!(ts2.unwrap().get("radius").copied(), Some(1000.0));
}
