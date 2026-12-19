//! `report/bidi.js` against the JS module run under node: isRtlCode, joinsAcross, shapeArabic (plain, a word, lam-alef,
//! marks, before/after context, the has() fallback forms), bidiClass, firstStrong, bidiLevels (base by first strong,
//! explicit dir, bracket pairs, explicit controls dropped, BN), reorderByLevel, visualLine (mirroring, pieces, dir,
//! shape:false) and bidiLine (simplified line order, null without RTL text).

use cc_markup::bidi::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_bidi_text() {
    assert_eq!(is_rtl_code(65), false);
    assert_eq!(is_rtl_code(1488), true);
    assert_eq!(is_rtl_code(1575), true);
    assert_eq!(is_rtl_code(65136), true);
    assert_eq!(joins_across(1575, 1604), false);
    assert_eq!(joins_across(1575, 32), false);
    assert_eq!(joins_across(1576, 1576), true);
    assert_eq!(joins_across(1575, 1570), false);
    assert_eq!(joins_across(1600, 1576), true);
    assert_eq!(shape_arabic("abc", &want("{}"), None), "abc");
    assert_eq!(shape_arabic("سلام", &want("{}"), None), "ﺳﻼﻡ");
    assert_eq!(shape_arabic("لا", &want("{}"), None), "ﻻ");
    assert_eq!(shape_arabic("لا ل", &want("{}"), None), "ﻻ ﻝ");
    assert_eq!(shape_arabic("سَلام", &want("{}"), None), "ﺳَﻼﻡ");
    assert_eq!(shape_arabic("abc س", &want("{}"), None), "abc ﺱ");
    assert_eq!(shape_arabic("سلام", &want(r##"{"before":"ا","after":"ب"}"##), None), "ﺳﻼﻣ");
    let has = |c: u32| c != 0xFEE0;
    assert_eq!(shape_arabic("سلام", &want("{}"), Some(&has)), "ﺳﻼﻡ");
    assert_eq!(shape_arabic("لا", &want("{}"), None), "ﻻ");
    assert_eq!(shape_arabic("پ", &want("{}"), None), "ﭖ");
    let has2 = |c: u32| c < 0xFE00;
    assert_eq!(shape_arabic("سلام", &want("{}"), Some(&has2)), "سلام");
    assert_eq!(bidi_class_of(65), "L");
    assert_eq!(bidi_class_of(48), "EN");
    assert_eq!(bidi_class_of(32), "WS");
    assert_eq!(bidi_class_of(46), "CS");
    assert_eq!(bidi_class_of(37), "ET");
    assert_eq!(bidi_class_of(43), "ES");
    assert_eq!(bidi_class_of(1488), "R");
    assert_eq!(bidi_class_of(1575), "AL");
    assert_eq!(bidi_class_of(1632), "AN");
    assert_eq!(bidi_class_of(1776), "EN");
    assert_eq!(bidi_class_of(1611), "NSM");
    assert_eq!(bidi_class_of(8206), "L");
    assert_eq!(bidi_class_of(8207), "R");
    assert_eq!(bidi_class_of(1564), "AL");
    assert_eq!(bidi_class_of(8234), "BN");
    assert_eq!(bidi_class_of(8203), "BN");
    assert_eq!(bidi_class_of(160), "CS");
    assert_eq!(bidi_class_of(8240), "ET");
    assert_eq!(bidi_class_of(8722), "ES");
    assert_eq!(bidi_class_of(12288), "WS");
    assert_eq!(bidi_class_of(10501), "ON");
    assert_eq!(bidi_class_of(1425), "NSM");
    assert_eq!(bidi_class_of(8233), "B");
    assert_eq!(bidi_class_of(133), "B");
    assert_eq!(first_strong("hello"), Value::from("ltr"));
    assert_eq!(first_strong("שלום abc"), Value::from("rtl"));
    assert_eq!(first_strong("123"), Value::Null);
    assert_eq!(first_strong(""), Value::Null);
    assert_eq!(first_strong("‏abc"), Value::from("rtl"));
    assert_eq!(first_strong("123שלום"), Value::from("rtl"));
    assert_eq!(stringify(&bidi_levels("abc", None)), stringify(&want(r##"{"levels":[0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("سلام abc", None)), stringify(&want(r##"{"levels":[1,1,1,1,1,2,2,2],"base":1,"rtl":true}"##)));
    assert_eq!(stringify(&bidi_levels("abc سلام", None)), stringify(&want(r##"{"levels":[0,0,0,0,1,1,1,1],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("abc", Some("rtl"))), stringify(&want(r##"{"levels":[2,2,2],"base":1,"rtl":true}"##)));
    assert_eq!(stringify(&bidi_levels("123 abc", None)), stringify(&want(r##"{"levels":[0,0,0,0,0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(
        stringify(&bidi_levels("abc (سلام) def", None)),
        stringify(&want(r##"{"levels":[0,0,0,0,0,1,1,1,1,0,0,0,0,0],"base":0,"rtl":false}"##))
    );
    assert_eq!(stringify(&bidi_levels("a\u{202B}\u{202C}b", None)), stringify(&want(r##"{"levels":[0,0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("x​y", None)), stringify(&want(r##"{"levels":[0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("שלום 12.5", None)), stringify(&want(r##"{"levels":[1,1,1,1,1,2,2,2,2],"base":1,"rtl":true}"##)));
    assert_eq!(stringify(&bidi_levels("1-2", None)), stringify(&want(r##"{"levels":[0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("", None)), stringify(&want(r##"{"levels":[],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("א ", None)), stringify(&want(r##"{"levels":[1,1],"base":1,"rtl":true}"##)));
    assert_eq!(stringify(&bidi_levels("abc ", None)), stringify(&want(r##"{"levels":[0,0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("-5", None)), stringify(&want(r##"{"levels":[0,0],"base":0,"rtl":false}"##)));
    assert_eq!(stringify(&bidi_levels("abc", Some("ltr"))), stringify(&want(r##"{"levels":[0,0,0],"base":0,"rtl":false}"##)));
    assert_eq!(
        stringify(&Value::Array(reorder_by_level(&want(r##"[{"n":"a","level":0},{"n":"b","level":1},{"n":"c","level":0}]"##)))),
        stringify(&want(r##"[{"n":"a","level":0},{"n":"b","level":1},{"n":"c","level":0}]"##))
    );
    assert_eq!(
        stringify(&Value::Array(reorder_by_level(&want(r##"[{"n":"a","level":2},{"n":"b","level":1}]"##)))),
        stringify(&want(r##"[{"n":"b","level":1},{"n":"a","level":2}]"##))
    );
    assert_eq!(stringify(&Value::Array(reorder_by_level(&want(r##"[]"##)))), stringify(&want(r##"[]"##)));
    assert_eq!(
        stringify(&Value::Array(reorder_by_level(&want(r##"[{"n":"a","level":1},{"n":"b","level":1}]"##)))),
        stringify(&want(r##"[{"n":"b","level":1},{"n":"a","level":1}]"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("abc"), &want(r##"{}"##), None)),
        stringify(&want(r##"{"text":"abc","rtl":false,"pieces":[{"text":"abc","level":0}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("سلام"), &want(r##"{}"##), None)),
        stringify(&want(r##"{"text":"ﻡﻼﺳ","rtl":true,"pieces":[{"text":"ﻡﻼﺳ","level":1}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("سلام abc"), &want(r##"{}"##), None)),
        stringify(&want(r##"{"text":"abc ﻡﻼﺳ","rtl":true,"pieces":[{"text":"abc","level":2},{"text":" ﻡﻼﺳ","level":1}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("(سلام)"), &want(r##"{}"##), None)),
        stringify(&want(r##"{"text":"(ﻡﻼﺳ)","rtl":true,"pieces":[{"text":"(ﻡﻼﺳ)","level":1}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("سلام [abc]"), &want(r##"{}"##), None)),
        stringify(&want(
            r##"{"text":"[abc] ﻡﻼﺳ","rtl":true,"pieces":[{"text":"[","level":1},{"text":"abc","level":2},{"text":"] ﻡﻼﺳ","level":1}]}"##
        ))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from(""), &want(r##"{}"##), None)),
        stringify(&want(r##"{"text":"","rtl":false,"pieces":[]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("سلام"), &want(r##"{"dir":"ltr"}"##), None)),
        stringify(&want(r##"{"text":"ﻡﻼﺳ","rtl":false,"pieces":[{"text":"ﻡﻼﺳ","level":1}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("abc"), &want(r##"{"dir":"rtl"}"##), None)),
        stringify(&want(r##"{"text":"abc","rtl":true,"pieces":[{"text":"abc","level":2}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("سلام"), &want(r##"{"shape":false}"##), None)),
        stringify(&want(r##"{"text":"مالس","rtl":true,"pieces":[{"text":"مالس","level":1}]}"##))
    );
    assert_eq!(
        stringify(&visual_line(&Value::from("abc سلام 12"), &want(r##"{}"##), None)),
        stringify(&want(
            r##"{"text":"abc 12 ﻡﻼﺳ","rtl":false,"pieces":[{"text":"abc ","level":0},{"text":"12","level":2},{"text":" ﻡﻼﺳ","level":1}]}"##
        ))
    );
    let measure = |s: &str, _r: &Value| s.chars().count() as f64;
    assert_eq!(
        stringify(&bidi_line(&want(r##"[{"s":"سلام abc","r":"x"}]"##), &measure)),
        stringify(&want(r##"{"rtl":true,"line":[{"s":"abc","r":"x","w":3},{"s":" ","r":"x","w":1},{"s":"مالس","r":"x","w":4}]}"##))
    );
    let measure = |s: &str, _r: &Value| s.chars().count() as f64;
    assert!(bidi_line(&want(r##"[{"s":"abc","r":"x"}]"##), &measure).is_null());
    let measure = |s: &str, _r: &Value| s.chars().count() as f64;
    assert_eq!(
        stringify(&bidi_line(&want(r##"[{"s":"abc","r":1},{"s":"שלום","r":2}]"##), &measure)),
        stringify(&want(r##"{"rtl":false,"line":[{"s":"abc","r":1,"w":3},{"s":"םולש","r":2,"w":4}]}"##))
    );
    let measure = |s: &str, _r: &Value| s.chars().count() as f64;
    assert!(bidi_line(&want(r##"[{"s":"12.5","r":0}]"##), &measure).is_null());
    let measure = |s: &str, _r: &Value| s.chars().count() as f64;
    assert!(bidi_line(&want(r##"[]"##), &measure).is_null());
}
