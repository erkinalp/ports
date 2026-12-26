//! `chest.js`'s stamp tools made from a selection (0.7.1 71.9, MRK-004): the `items` and page-content `content`
//! stamps (`stampTool`, `cleanTool`).

use cc_markup::chest::{clean_tool, export_chest, parse_chest, stamp_tool};
use cc_markup::clip::{item_of, make_clip};
use cc_markup::content_clip::{CONTENT_FORMAT, clean_content_clip};
use cc_markup::model::{Env, make_markup};
use serde_json::{Map, Value, json};

fn content_clip() -> Value {
    json!({"format": CONTENT_FORMAT, "v": 1, "source": "tab-1", "sheet": "f1:0", "at": "2026-12-26T00:00:00.000Z",
        "pdf": "JVBERi0AAAA=", "box": [10.0, 20.0, 110.0, 70.0], "rotate": 90.0, "n": 2, "kinds": {"shape": 1, "text": 1}})
}

#[test]
fn a_stamp_from_page_content_carries_its_clip() {
    let env = Env::default();
    let content = content_clip();
    let tk = stamp_tool(&env, "Page detail", None, Some(&content)).expect("a stamp tool");
    assert_eq!(tk["type"], json!("stamp"));
    assert_eq!(tk["name"], json!("Page detail"));
    assert_eq!(tk["label"], json!("Page detail"));
    assert_eq!(tk["content"], clean_content_clip(&content).unwrap());
    // cleaned again it is the same tool (an imported chest file)
    let again = clean_tool(&env, &tk, 0).unwrap();
    assert_eq!(again, tk);
    // a content stamp whose clip is not a clean content clip is refused
    assert!(stamp_tool(&env, "Bad", None, Some(&json!({"format": CONTENT_FORMAT, "v": 1, "pdf": "nope"}))).is_none());
    // no content and no items: a plain stamp, no content field
    let plain = stamp_tool(&env, "Approved", None, None).unwrap();
    assert!(plain.get("content").is_none() && plain.get("items").is_none());
}

#[test]
fn a_stamp_from_markups_carries_clip_items() {
    let mut env = Env::default();
    let f: Map<String, Value> = json!({"sheet": "f1:0", "type": "rect", "rect": [10.0, 20.0, 110.0, 70.0]}).as_object().unwrap().clone();
    let m = make_markup(&mut env, &f);
    let m2 = make_markup(&mut env, &f);
    // a stamp made from the selected markups' clip items (what `saveStamp` does for markups)
    let refs: Vec<&cc_markup::model::Markup> = vec![&m];
    let clip = make_clip(&env, &refs, "tab-1", "f1:0").expect("a clip");
    let items: Vec<Value> = clip.items.iter().cloned().map(Value::Object).collect();
    let tk = stamp_tool(&env, "My stamp", Some(&items), None).expect("a stamp tool");
    assert_eq!(tk["items"], json!(items));
    assert!(tk.get("content").is_none());
    assert_eq!(clean_tool(&env, &tk, 0).unwrap(), tk);
    // items that are not clip items are dropped; none left → no tool
    assert!(stamp_tool(&env, "Bad", Some(&[json!({"type": "foreign"})]), None).is_none());
    assert!(clean_tool(&env, &json!({"type": "stamp", "name": "X", "items": []}), 0).is_none());
    // itemOf round trip: the clip item is what cleanItem keeps
    let _ = m2;
    let mut it = item_of(&m);
    it.insert("type".into(), json!("rect"));
    assert!(cc_markup::clip::clean_item(&mut env, &Value::Object(it)).is_some());
}

#[test]
fn content_stamps_travel_in_a_chest_file() {
    let env = Env::default();
    let tk = stamp_tool(&env, "Page detail", None, Some(&content_clip())).unwrap();
    let text = export_chest(&env, std::slice::from_ref(&tk));
    let (tools, skipped) = parse_chest(&env, &text).expect("the chest parses");
    assert_eq!(skipped, 0);
    let back = tools.iter().find(|t| t["name"] == json!("Page detail")).expect("the content stamp is back");
    assert_eq!(back["content"], tk["content"]);
}
