//! `wheel-pad.js` against the JS module run under node: the 14 wheel-event cases (mouse steps, trackpad swipes,
//! fractional, sideways, pinch, deltaMode 1, wheelDeltaY multiples, a missing deltaMode) and the `until` the last
//! swipe left.

use cc_takeoff::wheel_pad::PadDetector;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_wheel_pad() {
    let evs = [
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":100,"timeStamp":1000}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":50,"timeStamp":10}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":12.5,"timeStamp":100}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":3,"deltaY":0,"timeStamp":200}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":4,"deltaY":60,"timeStamp":300}"##,
        r##"{"ctrlKey":false,"deltaMode":1,"deltaX":0,"deltaY":3,"timeStamp":400}"##,
        r##"{"ctrlKey":true,"deltaMode":0,"deltaX":1,"deltaY":1,"timeStamp":500}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":0,"timeStamp":600}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":120.5,"timeStamp":700}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":60,"wheelDeltaY":120,"timeStamp":800}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":60,"wheelDeltaY":100,"timeStamp":900}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":60,"wheelDeltaY":-120,"timeStamp":1000}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":49,"timeStamp":1100}"##,
        r##"{"ctrlKey":false,"deltaMode":0,"deltaX":0,"deltaY":-80,"timeStamp":1200}"##,
        r##"{"deltaY":100,"timeStamp":1300}"##,
    ];
    let exp = want(r##"[false,false,true,true,true,false,false,true,true,false,false,false,true,false,false]"##);
    let mut p = PadDetector::new();
    for (i, e) in evs.iter().enumerate() {
        let got = p.is_swipe(&want(e));
        assert_eq!(Value::from(got), exp[i], "event {i}");
    }
    assert_eq!(p.until, 1500.0);
}
