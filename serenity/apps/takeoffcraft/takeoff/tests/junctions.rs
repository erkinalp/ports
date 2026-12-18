//! `quantities/junctions.js` against the JS module run under node: junctionCuts (corners, tees, crossings, the thinner
//! wall losing the overlap, curved/invalid walls, the ends list) and cutFor.

use cc_takeoff::junctions::*;
use cc_takeoff::jv::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_wall_junctions() {
    let walls = want(
        r##"[{"id":"w1","a":[0,0],"b":[100,0],"t":200,"height":2700},{"id":"w2","a":[100,0],"b":[100,100],"t":200,"height":2700},{"id":"w3","a":[50,0],"b":[50,200],"t":100,"height":2400},{"id":"w5","a":[0,0],"b":[100,100],"t":50,"height":3000},{"id":"w6","a":[0,100],"b":[100,0],"t":70,"height":3000},{"id":"wc","a":[0,0],"b":[50,50],"t":100,"height":2700,"curved":true},{"id":"bad","a":[0,0],"b":[0,0],"t":10,"height":10}]"##,
    );
    let cuts = junction_cuts(&walls, 1.0);
    assert_eq!(
        stringify(&cuts),
        stringify(&want(
            r##"{"w1":{"face":{"length":135.35533905932738,"area":365459.4154601839},"overlap":{"length":135.35533905932738,"area":365459.4154601839},"ends":[{"with":"w5","kind":"tee","length":35.35533905932738},{"with":"w2","kind":"tee","length":100}]},"w2":{"face":{"length":135.35533905932738,"area":365459.4154601839},"overlap":{"length":0,"area":0},"ends":[{"with":"w1","kind":"corner","length":100},{"with":"w5","kind":"corner","length":35.35533905932738}]},"w3":{"face":{"length":269.7056274847714,"area":647293.5059634515},"overlap":{"length":0,"area":0},"ends":[{"with":"w1","kind":"corner","length":100},{"with":"w5","kind":"cross","length":70.71067811865476},{"with":"w6","kind":"cross","length":98.99494936611666}]},"w5":{"face":{"length":494.26406871192853,"area":1313086.5786510142},"overlap":{"length":494.26406871192853,"area":1313086.5786510142},"ends":[{"with":"w1","kind":"tee","length":141.4213562373095},{"with":"w2","kind":"tee","length":141.4213562373095},{"with":"w3","kind":"cross","length":141.4213562373095},{"with":"w6","kind":"cross","length":70.00000000000001}]},"w6":{"face":{"length":332.842712474619,"area":871248.9168102785},"overlap":{"length":282.842712474619,"area":721248.9168102785},"ends":[{"with":"w1","kind":"tee","length":141.4213562373095},{"with":"w3","kind":"cross","length":141.4213562373095},{"with":"w5","kind":"cross","length":50.000000000000014}]},"wc":{"face":{"length":0,"area":0},"overlap":{"length":0,"area":0},"ends":[]},"bad":{"face":{"length":0,"area":0},"overlap":{"length":0,"area":0},"ends":[]}}"##
        ))
    );
    assert_eq!(
        stringify(&junction_cuts(&walls, 2.0)),
        stringify(&want(
            r##"{"w1":{"face":{"length":135.35533905932738,"area":365459.4154601839},"overlap":{"length":135.35533905932738,"area":365459.4154601839},"ends":[{"with":"w5","kind":"tee","length":35.35533905932738},{"with":"w2","kind":"tee","length":100}]},"w2":{"face":{"length":135.35533905932738,"area":365459.4154601839},"overlap":{"length":0,"area":0},"ends":[{"with":"w1","kind":"corner","length":100},{"with":"w5","kind":"corner","length":35.35533905932738}]},"w3":{"face":{"length":269.7056274847714,"area":647293.5059634515},"overlap":{"length":0,"area":0},"ends":[{"with":"w1","kind":"corner","length":100},{"with":"w5","kind":"cross","length":70.71067811865476},{"with":"w6","kind":"cross","length":98.99494936611666}]},"w5":{"face":{"length":494.26406871192853,"area":1313086.5786510142},"overlap":{"length":494.26406871192853,"area":1313086.5786510142},"ends":[{"with":"w1","kind":"tee","length":141.4213562373095},{"with":"w2","kind":"tee","length":141.4213562373095},{"with":"w3","kind":"cross","length":141.4213562373095},{"with":"w6","kind":"cross","length":70.00000000000001}]},"w6":{"face":{"length":332.842712474619,"area":871248.9168102785},"overlap":{"length":282.842712474619,"area":721248.9168102785},"ends":[{"with":"w1","kind":"tee","length":141.4213562373095},{"with":"w3","kind":"cross","length":141.4213562373095},{"with":"w5","kind":"cross","length":50.000000000000014}]},"wc":{"face":{"length":0,"area":0},"overlap":{"length":0,"area":0},"ends":[]},"bad":{"face":{"length":0,"area":0},"overlap":{"length":0,"area":0},"ends":[]}}"##
        ))
    );
    assert_eq!(stringify(&junction_cuts(&want("[]"), 1.0)), stringify(&want("{}")));
    assert_eq!(stringify(&junction_cuts(&Value::Null, 1.0)), stringify(&want("{}")));
    assert_eq!(stringify(&cut_for(&cuts, "w1", "face")), stringify(&want(r##"{"length":135.35533905932738,"area":365459.4154601839}"##)));
    assert_eq!(
        stringify(&cut_for(&cuts, "w1", "overlap")),
        stringify(&want(r##"{"length":135.35533905932738,"area":365459.4154601839}"##))
    );
    assert_eq!(
        stringify(&cut_for(&cuts, "w5", "overlap")),
        stringify(&want(r##"{"length":494.26406871192853,"area":1313086.5786510142}"##))
    );
    assert_eq!(stringify(&cut_for(&cuts, "w5", "centre")), stringify(&want(r##"{"length":0,"area":0}"##)));
    assert_eq!(stringify(&cut_for(&cuts, "zz", "face")), stringify(&want(r##"{"length":0,"area":0}"##)));
    assert_eq!(stringify(&cut_for(&Value::Null, "w1", "face")), stringify(&want(r##"{"length":0,"area":0}"##)));
}
