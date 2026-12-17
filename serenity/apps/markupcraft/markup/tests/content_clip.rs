//! `content-clip.js` clean/paste helpers.

use cc_markup::content_clip::{CONTENT_FORMAT, clean_content_clip, paste_content};
use serde_json::json;

#[test]
fn content_clips_clean_and_paste() {
    let raw = json!({"format": CONTENT_FORMAT, "v": 1, "pdf": "JVBERi0AAAA=", "box": [10, 20, 110, 70], "rotate": 90, "n": 2, "kinds": {"shape": 2}});
    let c = clean_content_clip(&raw).unwrap();
    assert_eq!(c["pdf"], json!("JVBERi0AAAA="));
    assert_eq!(c["box"], json!([10.0, 20.0, 110.0, 70.0]));
    assert_eq!(c["n"], json!(2));
    let item = paste_content(&c, Some(0.0), Some([5.0, 5.0]), None, "p1").unwrap();
    assert_eq!(item["kind"], json!("pdf"));
    assert_eq!(item["box"], json!([10.0, 20.0, 110.0, 70.0]));
    assert_eq!(clean_content_clip(&json!({"format": CONTENT_FORMAT, "v": 1, "pdf": "nope", "box": [0, 0, 1, 1]})), None);
}
