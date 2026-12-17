//! The image parts of `legend.js` (stripRules, readLegend, distinctTurns, searchSheet) against values from the JS
//! module run under node.

use cc_takeoff::legend::{distinct_turns, read_legend, search_sheet, strip_rules};
use cc_takeoff::matchbox::Raster;
use serde_json::{Value, json};

fn f32v(x: f64) -> f64 {
    f64::from(x as f32)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * 1.0f64.max(a.abs()).max(b.abs())
}
fn close_data(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| close(*x, *y))
}

#[test]
fn legend_image_helpers_follow_the_js() {
    let (w, h) = (30usize, 20usize);
    let mut data = vec![0.0f64; w * h];
    for x in 0..w {
        data[x] = f32v(0.9);
    }
    for y in 0..h {
        data[y * w] = f32v(0.9);
    }
    for y in 4..9 {
        for x in 4..9 {
            let on = (y == 4 || y == 8) || (x == 4 || x == 8) || (y == 6 && x == 6);
            data[y * w + x] = if on { f32v(0.9) } else { 0.0 };
        }
    }
    let ink = Raster { w, h, data: data.clone() };
    let labels = vec![
        json!({"text": "Fire door", "x0": 12, "y0": 4, "x1": 28, "y1": 9}),
        json!({"text": "Title", "x0": 2, "y0": 10, "x1": 20, "y1": 14}),
    ];
    let mut stripped = ink.clone();
    strip_rules(&mut stripped, 0.5);
    assert!(stripped.data.iter().all(|v| *v == 0.0 || (v - f32v(0.9)).abs() < 1e-9), "only the symbol's ink remains");
    assert!(stripped.data[0] == 0.0 && stripped.data[4 * w + 4] > 0.1);
    let r = read_legend(&ink, &labels, "auto");
    assert_eq!(r.get("side").and_then(Value::as_str), Some("left"));
    let entries = r.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    assert_eq!(e.get("label").and_then(Value::as_str), Some("Fire door"));
    assert_eq!(e.get("box"), Some(&json!({"x": 4, "y": 4, "w": 5, "h": 4})));
    assert_eq!(e.get("problem"), Some(&Value::Null));
    assert_eq!(e.get("tpl").and_then(|t| t.get("w")).and_then(Value::as_u64), Some(7));
    assert_eq!(e.get("tpl").and_then(|t| t.get("h")).and_then(Value::as_u64), Some(7));
    let d: Vec<f64> = e
        .get("tpl")
        .and_then(|t| t.get("data"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|v| v.as_f64().unwrap_or(0.0))
        .collect();
    let exp = [
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.,
        0.,
        0.8999999761581421,
        0.,
        0.,
        0.,
        0.8999999761581421,
        0.,
        0.,
        0.8999999761581421,
        0.,
        0.8999999761581421,
        0.,
        0.8999999761581421,
        0.,
        0.,
        0.8999999761581421,
        0.,
        0.,
        0.,
        0.8999999761581421,
        0.,
        0.,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.8999999761581421,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
        0.,
    ];
    assert!(close_data(&d, &exp), "tpl data {d:?}");

    let sq = Raster { w: 4, h: 4, data: vec![1., 1., 1., 1., 1., 0., 0., 1., 1., 0., 0., 1., 1., 1., 1., 1.] };
    let ln = Raster { w: 4, h: 4, data: vec![1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.] };
    assert_eq!(distinct_turns(&sq, false), vec![0.0]);
    assert_eq!(distinct_turns(&ln, false), vec![0.0, 180.0, 90.0, 270.0]);
    assert_eq!(distinct_turns(&sq, true), vec![0.0, 15.0, 75.0]);

    let img = Raster {
        w: 5,
        h: 5,
        data: vec![0., 0., 0., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 1., 0., 0., 0., 1., 0., 0., 0., 0., 0., 0., 0.],
    };
    let tpl = json!({"w": 3, "h": 3, "data": [0, 0, 0, 0, 1, 0, 0, 1, 1]});
    let jobs = vec![json!({"key": "a", "tpl": tpl, "floor": 0.5}), json!({"key": "b", "tpl": tpl, "floor": 0.5, "problem": "bad"})];
    let s = search_sheet(&img, &jobs, Some(&[0.0, 90.0]), Some([0.4, 2.5]), 0);
    let a = s.get("a").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(a.len(), 2);
    assert_eq!(a[0], json!({"x": 1, "y": 0, "w": 3, "h": 3, "rot": 0.0, "score": a[0].get("score").cloned().unwrap_or(Value::Null)}));
    assert_eq!((a[0].get("x").and_then(Value::as_u64), a[0].get("y").and_then(Value::as_u64)), (Some(1), Some(0)));
    assert_eq!(
        (a[1].get("x").and_then(Value::as_u64), a[1].get("y").and_then(Value::as_u64), a[1].get("rot").and_then(Value::as_f64)),
        (Some(2), Some(1), Some(90.0))
    );
    assert!(close(a[0].get("score").and_then(Value::as_f64).unwrap_or(0.0), 0.8985310729254219));
    assert!(s.get("b").and_then(Value::as_array).is_some_and(Vec::is_empty));
}
