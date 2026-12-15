//! `modeltakeoff/measure.js` against the JS module run under node: the unit cube, a 10×3×0.2 wall, an open triangle,
//! the matrix transform, stride 6, a tilted roof (plan/slope, side null), two pieces added, and the empty case.

use cc_takeoff::model_measure::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            (x - y).abs() <= 1e-9 * 1.0f64.max(x.abs()).max(y.abs())
        }
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| close(v, w)).unwrap_or(false)),
        _ => false,
    }
}

fn check(got: &Value, exp: &str) {
    let e = want(exp);
    assert!(close(got, &e), "got {got} expected {e}");
}

fn box_mesh(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> (Vec<f64>, Vec<i64>) {
    let v = vec![x0, y0, z0, x1, y0, z0, x1, y1, z0, x0, y1, z0, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1];
    let f = [[0i64, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5]];
    let mut i = Vec::new();
    for q in f {
        i.push(q[0]);
        i.push(q[1]);
        i.push(q[2]);
        i.push(q[0]);
        i.push(q[2]);
        i.push(q[3]);
    }
    (v, i)
}

#[test]
fn the_model_measure() {
    assert_eq!(WELD, 1e-5);
    let (cv, ci) = box_mesh(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
    check(
        &measure_mesh(&cv, &ci, 3, None),
        r##"{"tris": 12, "bbox": {"min": [0, 0, 0], "max": [1, 1, 1]}, "surface": 6, "volume": 0.9999999999999999, "open": 0, "plan": 1, "slope": 1, "side": 1, "sideExact": true, "run": 1, "thick": 1, "height": 1, "long": 1}"##,
    );
    let (wv, wi) = box_mesh(0.0, 0.0, 0.0, 10.0, 3.0, 0.2);
    check(
        &measure_mesh(&wv, &wi, 3, None),
        r##"{"tris": 12, "bbox": {"min": [0, 0, 0], "max": [10, 3, 0.2]}, "surface": 65.19999999999999, "volume": 6, "open": 0, "plan": 2, "slope": 2, "side": 30, "sideExact": true, "run": 10, "thick": 0.20000000000000062, "height": 3, "long": 10}"##,
    );
    check(
        &measure_mesh(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], &[0, 1, 2], 3, None),
        r##"{"tris": 1, "bbox": {"min": [0, 0, 0], "max": [1, 1, 0]}, "surface": 0.5, "volume": null, "open": 1, "plan": 0, "slope": 0, "side": 0.25, "sideExact": true, "run": 1, "thick": 6.123233995736766e-17, "height": 1, "long": 1.414213562373095}"##,
    );
    let m4 = [2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 5.0, 0.0, 0.0, 1.0];
    check(
        &measure_mesh(&cv, &ci, 3, Some(&m4)),
        r##"{"tris": 12, "bbox": {"min": [5, 0, 0], "max": [7, 2, 2]}, "surface": 24, "volume": 8, "open": 0, "plan": 4, "slope": 4, "side": 4, "sideExact": true, "run": 2, "thick": 2, "height": 2, "long": 2}"##,
    );
    let mut v6: Vec<f64> = Vec::new();
    let mut k = 0usize;
    while k < cv.len() {
        v6.extend_from_slice(&[cv[k], cv[k + 1], cv[k + 2], 0.0, 0.0, 1.0]);
        k += 3;
    }
    check(
        &measure_mesh(&v6, &ci, 6, None),
        r##"{"tris": 12, "bbox": {"min": [0, 0, 0], "max": [1, 1, 1]}, "surface": 6, "volume": 0.9999999999999999, "open": 0, "plan": 1, "slope": 1, "side": 1, "sideExact": true, "run": 1, "thick": 1, "height": 1, "long": 1}"##,
    );
    check(
        &measure_mesh(
            &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 10.0, 2.0, 3.4641016151377544, 0.0, 2.0, 3.4641016151377544],
            &[0, 2, 1, 0, 3, 2],
            3,
            None,
        ),
        r##"{"tris": 2, "bbox": {"min": [0, 0, 0], "max": [10, 2, 3.4641016151377544]}, "surface": 40, "volume": null, "open": 1, "plan": 34.64101615137754, "slope": 40, "side": null, "sideExact": true, "run": 3.4641016151377544, "thick": 10, "height": 2, "long": 10}"##,
    );
    let mut mm = Measure::new();
    mm.add(&cv, 3, &ci, None);
    mm.add(&wv, 3, &wi, None);
    check(
        &mm.done(),
        r##"{"tris": 24, "bbox": {"min": [0, 0, 0], "max": [10, 3, 1]}, "surface": 71.19999999999999, "volume": 7, "open": 0, "plan": 3, "slope": 3, "side": 31, "sideExact": true, "run": 10, "thick": 1, "height": 3, "long": 10.126199013228183}"##,
    );
    assert!(measure_mesh(&[], &[], 3, None).is_null());
    assert!(Measure::new().done().is_null());
}
