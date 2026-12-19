//! The picture arithmetic (`picture.js`, MW.526) and selectable page text (`textselect.js`, 0.7.1 71.10) against the JS
//! modules' own answers (run under node).

use cc_markup::json::stringify;
use cc_markup::picture::*;
use cc_markup::textsearch::{Item, text_index};
use cc_markup::textselect::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}

#[test]
fn the_picture() {
    let r = picture_region(612.0, 792.0, [100.0, 100.0, 200.0, 150.0], 900.0, None);
    assert!(same(&r, &json!({ "x0": 64, "y0": 64, "w": 172, "h": 122, "scale": 5.232558139534884, "width": 901, "height": 639 })));
    assert!(same(&region_fractions(&r, 612.0, 792.0), &json!([0.1046, 0.7652, 0.3856, 0.9192])));
    assert!(same(
        &picture_region(612.0, 792.0, [0.0, 0.0, 700.0, 900.0], 900.0, Some(50.0)),
        &json!({ "x0": 0, "y0": 0, "w": 612, "h": 792, "scale": 1.1363636363636365, "width": 696, "height": 901 })
    ));
    assert!(same(
        &picture_region(612.0, 792.0, [10.0, 10.0, 20.0, 20.0], 2000.0, None),
        &json!({ "x0": 0, "y0": 0, "w": 82, "h": 82, "scale": 6, "width": 492, "height": 492 })
    ));
    assert!(same(&picture_options(&json!({})).unwrap_or(Value::Null), &json!({ "size": 900, "margin": null, "redline": true })));
    assert!(same(
        &picture_options(&json!({ "size": 500.4, "margin": 10, "redline": false })).unwrap_or(Value::Null),
        &json!({ "size": 500, "margin": 10, "redline": false })
    ));
    assert!(same(
        &picture_options(&json!({ "size": "300" })).unwrap_or(Value::Null),
        &json!({ "size": 300, "margin": null, "redline": true })
    ));
    assert_eq!(picture_options(&json!({ "size": 100 })).unwrap_err(), "size is pixels on the long side, 200 to 2000.");
    assert_eq!(picture_options(&json!({ "margin": -1 })).unwrap_err(), "margin is points of sheet around the markup, 0 to 1000.");
}

#[test]
fn the_selectable_text() {
    let items = vec![
        Item { str: "Hello".into(), transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 700.0]), width: 30.0, has_eol: false },
        Item { str: "world".into(), transform: Some(vec![10.0, 0.0, 0.0, 10.0, 140.0, 700.0]), width: 25.0, has_eol: false },
        Item { str: "Next line".into(), transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 680.0]), width: 45.0, has_eol: true },
    ];
    let idx = text_index(items);
    assert_eq!(idx.text, "Hello world Next line\n");
    let words = words_of(&idx);
    assert!(same(
        &Value::Array(words.clone()),
        &json!([
            { "start": 0, "end": 5, "box": [100, 697.8, 130, 709] },
            { "start": 6, "end": 11, "box": [140, 697.8, 165, 709] },
            { "start": 12, "end": 16, "box": [100, 677.8, 120, 689] },
            { "start": 17, "end": 21, "box": [125, 677.8, 145, 689] }
        ])
    ));
    assert_eq!(word_at(&words, [110.0, 702.0], 0.0), 0);
    assert_eq!(word_at(&words, [500.0, 500.0], 0.0), -1);
    assert_eq!(word_at(&words, [115.0, 702.0], 10.0), 0);
    assert!(between(&words, [110.0, 702.0], [150.0, 690.0]) == vec![0, 1, 2, 3]);
    assert!(between(&words, [500.0, 500.0], [150.0, 690.0]) == vec![1, 2, 3]);
    assert!(between(&[], [0.0, 0.0], [1.0, 1.0]).is_empty());
    assert!(between(&words, [150.0, 690.0], [110.0, 702.0]) == vec![0, 1, 2, 3]);
    assert!(in_box(&words, [90.0, 670.0, 200.0, 710.0]) == vec![0, 1, 2, 3]);
    assert!(in_box(&words, [0.0, 0.0, 50.0, 50.0]).is_empty());
    assert_eq!(selection_text(&idx, &words, &[2, 0, 1]), "Hello world Next");
    assert_eq!(selection_text(&idx, &words, &[2, 0, 0]), "Hello Next");
    assert_eq!(selection_text(&idx, &words, &[5, 0]), "Hello");
    assert_eq!(selection_text(&idx, &words, &[]), "");
}
