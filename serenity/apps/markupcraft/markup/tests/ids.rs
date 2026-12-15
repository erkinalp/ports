//! Session-tag ids (`history/ids.js`) against the JS module run under node: the number in an id, the tags, the block a
//! session takes, next_number, saved_counter, id_numbers and narrow_ids.

use cc_markup::ids::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn seq(v: Vec<f64>) -> impl FnMut() -> f64 {
    let mut s = v;
    move || s.remove(0)
}

#[test]
fn the_session_ids() {
    let nums: Vec<f64> = ["m42", "d7", "abc", "m4503599627370497", "x12y", "12"].iter().map(|x| id_number(x)).collect();
    assert_eq!(nums, [42.0, 7.0, 0.0, 4503599627370497.0, 0.0, 12.0]);
    assert_eq!(max_of(&[0.0, 5.0, 3.0]), 5.0);
    assert_eq!((tag_of(2097152.0), tag_of(0.0), tag_of(2097153.0)), (1.0, 0.0, 1.0));
    assert_eq!(random_tag(&[1.0, 2.0], &mut seq(vec![1.0, 2.0, 3.0])), Ok(3.0));
    // a block: the tag is one the file's numbers do not use
    let mut r = seq(vec![100.0]);
    assert_eq!(open_block(None, "", 5.0, &[7.0, 2097153.0], false, &mut r), Ok(209715201.0));
    let mut r = seq(vec![7.0]);
    assert_eq!(open_block(None, "", 5.0, &[7.0, 2097153.0], true, &mut r), Ok(14680064.0));
    let mut h = IdBlocks::default();
    let mut r = seq(vec![50.0]);
    assert_eq!(open_block(Some(&mut h), "", 10.0, &[], false, &mut r), Ok(104857601.0));
    let b = block_of_key(&h, "").unwrap_or_default();
    assert_eq!((b.base, b.raised, b.tag), (10.0, 104857601.0, 50.0));
    // a counter past the end of a tag's numbers draws a new tag
    let mut r = seq(vec![77.0]);
    assert_eq!(next_number(2097152.0, Some(&mut h), "", &mut r), Ok(161480705.0));
    assert_eq!(block_of_key(&h, "").map(|b| b.tag), Some(77.0));
    let mut r = seq(vec![99.0]);
    assert_eq!(next_number(5.0, Some(&mut h), "", &mut r), Ok(5.0));
    assert_eq!(saved_counter(Some(&h), "", 104857601.0), 10.0);
    assert_eq!(saved_counter(Some(&h), "", 104857602.0), 104857602.0);
    let mut s = 3.0;
    let mut r = seq(vec![]);
    assert_eq!(take_number(&mut s, &mut r), Ok(3.0));
    assert_eq!(s, 4.0);
    let obj = json!({ "items": [{ "id": "m4503599627370497", "name": "A" }, { "id": "m999999999", "name": "B" }],
        "refs": ["m4503599627370497", "f4503599627370497.face@m999999999", "x12345678901/7"],
        "points": [{ "id": "m4503599627370497" }], "link": { "from": "m4503599627370497", "to": "m999999999" },
        "numericId": { "id": 4503599627370497u64 } });
    assert_eq!(id_numbers(&obj, false), [4503599627370497.0, 999999999.0]);
    assert_eq!(id_numbers(&obj, true), [4503599627370497.0, 999999999.0, 4503599627370497.0]);
    // save for an older version: the big ids numbered again, the references rewritten
    let n = narrow_ids(&obj, None, OLD_LIMIT, false).unwrap_or_else(|e| panic!("narrow: {e}"));
    assert_eq!(n.floor, 1000000000.0);
    assert_eq!(n.map, [(4503599627370497.0, 1000000000.0)]);
    let want: Value = serde_json::from_str(r#"{"items":[{"id":"m1000000000","name":"A"},{"id":"m999999999","name":"B"}],"refs":["m1000000000","f1000000000.face@m999999999","x12345678901/7"],"points":[{"id":"m1000000000"}],"link":{"from":"m1000000000","to":"m999999999"},"numericId":{"id":4503599627370497}}"#).unwrap_or(Value::Null);
    assert_eq!(stringify(&n.obj), stringify(&want));
    // the ids do not fit below the limit
    let over = json!([{ "id": "m2147483647" }, { "id": "m3000000000" }]);
    assert_eq!(narrow_ids(&over, None, OLD_LIMIT, false).err(), Some("the ids do not fit below 2147483647".to_string()));
}
