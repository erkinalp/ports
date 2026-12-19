//! `arc-tool.js` against the JS module run under node: the step machine (points, values, pointer, preview, back,
//! finish including 3P's clicked points and the error codes) and the typed values (degrees, direction with
//! rotation, lengths, the error keys).

use cc_markup::arc_tool::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_arc_tool() {
    assert_eq!(ARC_METHODS.to_vec(), vec!["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL"]);
    let mut s = arc_session("SCA");
    assert_eq!(s.method(), "SCA");
    assert_eq!(stringify(&Value::Array(s.roles())), stringify(&want(r##"["start","center","angle"]"##)));
    assert_eq!(s.role(), Some("start"));
    assert!(!s.numeric());
    assert!(!s.started());
    assert!(s.v().is_empty());
    assert!(s.point(&want("[80,50]")));
    assert_eq!(s.role(), Some("center"));
    assert!(s.point(&want("[50,50]")));
    assert_eq!(s.role(), Some("angle"));
    assert!(s.numeric());
    assert_eq!(
        stringify(&s.pointer(&want("[50,80]"))),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert!(s.value(std::f64::consts::FRAC_PI_2));
    assert!(s.role().is_none());
    assert_eq!(stringify(&s.finish()), stringify(&want(r##"{"pts":[[80,50],[71.21320343559643,71.21320343559643],[50,80]]}"##)));
    // previews
    let mut s2 = arc_session("SCA");
    s2.point(&want("[80,50]"));
    s2.point(&want("[50,50]"));
    assert_eq!(
        stringify(&s2.preview(&want("[50,80]"))),
        stringify(&want(r##"{"pts":[[80,50],[71.21320343559643,71.21320343559643],[50,80]]}"##))
    );
    assert_eq!(stringify(&arc_session("SCA").preview(&want("[10,10]"))), stringify(&want(r##"{}"##)));
    let mut s3 = arc_session("SCA");
    s3.point(&want("[80,50]"));
    assert_eq!(stringify(&s3.preview(&want("[50,80]"))), stringify(&want(r##"{"guide":[[80,50],[50,80]]}"##)));
    // 3P: the clicked points are stored as they are
    let mut t = arc_session("3P");
    assert_eq!(stringify(&t.preview(&want("[10,10]"))), stringify(&want(r##"{}"##)));
    assert!(t.point(&want("[80,50]")));
    assert!(t.point(&want("[50,80]")));
    assert_eq!(stringify(&t.preview(&want("[20,50]"))), stringify(&want(r##"{"pts":[[80,50],[50,80],[20,50.00000000000001]]}"##)));
    assert_eq!(stringify(&t.finish()), stringify(&want("{\"error\":\"incomplete\"}")));
    assert!(t.point(&want("[20,50]")));
    assert_eq!(stringify(&t.finish()), stringify(&want(r##"{"pts":[[80,50],[50,80],[20,50]]}"##)));
    let mut c = arc_session("3P");
    c.point(&want("[0,0]"));
    c.point(&want("[1,1]"));
    c.point(&want("[2,2]"));
    assert_eq!(stringify(&c.finish()), stringify(&want("{\"error\":\"line\"}")));
    let mut inc = arc_session("3P");
    inc.point(&want("[80,50]"));
    assert_eq!(stringify(&inc.finish()), stringify(&want("{\"error\":\"incomplete\"}")));
    let mut na = arc_session("SCA");
    na.point(&want("[80,50]"));
    na.point(&want("[50,50]"));
    assert!(!na.point(&want("[10,10]")));
    assert!(!arc_session("SCA").value(1.0));
    let mut b = arc_session("SCA");
    b.point(&want("[80,50]"));
    b.point(&want("[50,50]"));
    assert!(b.back());
    assert!(b.back());
    assert!(!b.back());
    assert!(b.v().is_empty());
    assert_eq!(b.role(), Some("start"));
    assert!(!b.started());
    assert_eq!(arc_session("zz").method(), "3P");
    // typed values
    let cal = 0.35277777777777775f64;
    assert_eq!(stringify(&typed_value("angle", "90", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":1.5707963267948966}"##)));
    assert_eq!(stringify(&typed_value("angle", "-45", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":-0.7853981633974483}"##)));
    assert_eq!(stringify(&typed_value("angle", "12.5°", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":0.2181661564992912}"##)));
    assert_eq!(stringify(&typed_value("angle", "−30", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":-0.5235987755982988}"##)));
    assert_eq!(stringify(&typed_value("direction", "90", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":1.5707963267948966}"##)));
    assert_eq!(stringify(&typed_value("direction", "90", Some(cal), "ft", 45.0)), stringify(&want(r##"{"value":2.356194490192345}"##)));
    assert_eq!(stringify(&typed_value("angle", "abc", Some(cal), "ft", 0.0)), stringify(&want(r##"{"error":"arc.err.degrees"}"##)));
    assert_eq!(stringify(&typed_value("angle", "", Some(cal), "ft", 0.0)), stringify(&want(r##"{"error":"arc.err.degrees"}"##)));
    assert_eq!(stringify(&typed_value("length", "12'", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":10368.000000000002}"##)));
    assert_eq!(stringify(&typed_value("length", "3", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":2592.0000000000005}"##)));
    assert_eq!(stringify(&typed_value("length", "-3", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":-2592.0000000000005}"##)));
    assert_eq!(stringify(&typed_value("length", "", Some(cal), "ft", 0.0)), stringify(&want(r##"{"error":"sketch.err.length"}"##)));
    assert_eq!(stringify(&typed_value("radius", "4\"", Some(cal), "ft", 0.0)), stringify(&want(r##"{"value":288}"##)));
    assert_eq!(stringify(&typed_value("length", "3", None, "ft", 0.0)), stringify(&want(r##"{"error":"sketch.err.scale"}"##)));
    assert_eq!(stringify(&typed_value("length", "3", Some(0.0), "ft", 0.0)), stringify(&want(r##"{"error":"sketch.err.scale"}"##)));
}
