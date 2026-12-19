//! `quantities/casings.js` against the JS module run under node: the defaults, cleanCasings, stockPieces, and casingsOf
//! (doors only; with windows; non-outer walls on both faces; jamb extensions by wall vs frame depth; openings skipped).

use cc_takeoff::casings::*;
use cc_takeoff::jv::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_casings() {
    assert_eq!(stringify(&casing_defaults()), stringify(&want(r##"{"width":60,"stock":2400,"frame":115,"windows":false}"##)));
    assert_eq!(stringify(&clean_casings(&want(r##"null"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_casings(&want(r##"[]"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_casings(&want(r##""x""##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_casings(&want(r##"{}"##))), stringify(&want(r##"{"width":60,"stock":2400,"frame":115,"windows":false}"##)));
    assert_eq!(
        stringify(&clean_casings(&want(r##"{"width":80,"stock":3000,"frame":140,"windows":true}"##))),
        stringify(&want(r##"{"width":80,"stock":3000,"frame":140,"windows":true}"##))
    );
    assert_eq!(stringify(&clean_casings(&want(r##"{"width":0}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_casings(&want(r##"{"stock":99}"##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&clean_casings(&want(r##"{"width":60,"windows":"yes"}"##))),
        stringify(&want(r##"{"width":60,"stock":2400,"frame":115,"windows":false}"##))
    );
    assert_eq!(
        stringify(&clean_casings(&want(r##"{"width":null,"stock":null}"##))),
        stringify(&want(r##"{"width":60,"stock":2400,"frame":115,"windows":false}"##))
    );
    assert_eq!(stock_pieces(&[], 2400.0), 0.0);
    assert_eq!(stock_pieces(&[0.0, 0.001, 2400.0], 2400.0), 1.0);
    assert_eq!(stock_pieces(&[2401.0], 2400.0), 2.0);
    assert_eq!(stock_pieces(&[5000.0], 2400.0), 3.0);
    assert_eq!(stock_pieces(&[1000.0, 1000.0, 1000.0], 2400.0), 2.0);
    assert_eq!(stock_pieces(&[1000.0, 1000.0, 1000.0], 2400.0), 2.0);
    assert_eq!(stock_pieces(&[2000.0], 2400.0), 1.0);
    assert_eq!(stock_pieces(&[1.0], 0.0), 0.0);
    let openings = want(
        r##"[{"id":"d1","kind":"door","width":900,"height":2100,"wall":250,"exterior":true},{"id":"d2","kind":"door","width":800,"height":2000,"wall":200,"exterior":false},{"id":"w1","kind":"window","width":1200,"height":1200,"wall":300,"exterior":true,"frame":150},{"id":"w2","kind":"window","width":600,"height":900,"wall":120,"exterior":true},{"id":"x","kind":"door","width":0,"height":2000,"wall":200},{"id":"y","kind":"sliding","width":900,"height":2000,"wall":200},{"id":"d3","kind":"door","width":900,"height":2100,"wall":250,"exterior":false,"frame":180}]"##,
    );
    assert_eq!(
        stringify(&casings_of(&openings, &want(r##"{"width":60,"stock":2400,"frame":115,"windows":false}"##))),
        stringify(&want(
            r##"{"rows":[{"id":"d1","kind":"door","sides":1,"length":5220,"cuts":[2160,2160,1020],"jamb":{"length":5100,"width":135}},{"id":"d2","kind":"door","sides":2,"length":9840,"cuts":[2060,2060,920,2060,2060,920],"jamb":{"length":4800,"width":85}},{"id":"d3","kind":"door","sides":2,"length":10440,"cuts":[2160,2160,1020,2160,2160,1020],"jamb":{"length":5100,"width":70}}],"cuts":[2160,2160,1020,2060,2060,920,2060,2060,920,2160,2160,1020,2160,2160,1020],"length":25500,"pieces":13,"jambLength":15000}"##
        ))
    );
    assert_eq!(
        stringify(&casings_of(&openings, &want(r##"{"width":60,"stock":2400,"frame":115,"windows":true}"##))),
        stringify(&want(
            r##"{"rows":[{"id":"d1","kind":"door","sides":1,"length":5220,"cuts":[2160,2160,1020],"jamb":{"length":5100,"width":135}},{"id":"d2","kind":"door","sides":2,"length":9840,"cuts":[2060,2060,920,2060,2060,920],"jamb":{"length":4800,"width":85}},{"id":"w1","kind":"window","sides":1,"length":3720,"cuts":[1260,1260,1320],"jamb":{"length":3600,"width":150}},{"id":"w2","kind":"window","sides":1,"length":2520,"cuts":[960,960,720],"jamb":{"length":2400,"width":5}},{"id":"d3","kind":"door","sides":2,"length":10440,"cuts":[2160,2160,1020,2160,2160,1020],"jamb":{"length":5100,"width":70}}],"cuts":[2160,2160,1020,2060,2060,920,2060,2060,920,1260,1260,1320,960,960,720,2160,2160,1020,2160,2160,1020],"length":31740,"pieces":16,"jambLength":21000}"##
        ))
    );
    assert_eq!(
        stringify(&casings_of(&openings, &want("null"))),
        stringify(&want(r##"{"rows":[],"length":0,"cuts":[],"pieces":0,"jambLength":0}"##))
    );
    assert_eq!(
        stringify(&casings_of(&want("null"), &want(r##"{"width":60,"stock":2400,"frame":115,"windows":true}"##))),
        stringify(&want(r##"{"rows":[],"cuts":[],"length":0,"pieces":0,"jambLength":0}"##))
    );
}
