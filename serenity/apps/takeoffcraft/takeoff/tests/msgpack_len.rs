//! `live-client.js`'s `pack(value).length` — the sizes `sizeOfOps` adds up — against the JS module under node.

use cc_takeoff::msgpack_len::packed_len;
use serde_json::json;

#[test]
fn the_lengths_match_the_js_packer() {
    // (value, pack(value).length) printed by node for the same values
    let cases: Vec<(serde_json::Value, f64)> = vec![
        (json!(null), 1.0),
        (json!(true), 1.0),
        (json!(false), 1.0),
        (json!(0), 1.0),
        (json!(127), 1.0),
        (json!(128), 2.0),
        (json!(255), 2.0),
        (json!(256), 3.0),
        (json!(65535), 3.0),
        (json!(65536), 5.0),
        (json!(4294967295u64), 5.0),
        (json!(4294967296u64), 9.0),
        (json!(-1), 1.0),
        (json!(-32), 1.0),
        (json!(-33), 2.0),
        (json!(-128), 2.0),
        (json!(-129), 3.0),
        (json!(-32768), 3.0),
        (json!(-32769), 5.0),
        (json!(-2147483648i64), 5.0),
        (json!(-2147483649i64), 9.0),
        (json!(1.5), 9.0),
        (json!(1e20), 9.0),
        (json!("abc"), 4.0),
        (json!("x".repeat(31)), 32.0),
        (json!("x".repeat(32)), 34.0),
        (json!("x".repeat(256)), 259.0),
        (json!("é"), 3.0),
        (json!(format!("{}é", "a".repeat(31))), 35.0),
        (json!([1, 2, 3]), 4.0),
        (serde_json::Value::Array((0..16).map(|i| json!(i)).collect()), 19.0),
        (json!({"a": 1, "b": "x"}), 8.0),
        (serde_json::Value::Object((0..16).map(|i| (format!("k{i}"), json!(i))).collect()), 73.0),
        (json!({"a": [1, {"b": "héllo"}], "c": true}), 18.0),
    ];
    for (v, want) in cases {
        assert_eq!(packed_len(&v), want, "value {}", serde_json::to_string(&v).unwrap_or_default());
    }
}
