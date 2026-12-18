//! `quantities/masonry.js` against the JS module run under node: the constants, masonryLeaves (flagged / core fallback),
//! unitsPerArea, widthsAcross (rounding), and masonryOf (own/method/no waste, the extra and allowance, leaves, order
//! rounding, mortar null without a unit width, no unit size → null, no leaves).

use cc_takeoff::jv::stringify;
use cc_takeoff::masonry::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_masonry_count() {
    assert_eq!(PER_M2, 1000000.0);
    assert_eq!(PER_FT2, 304.8 * 304.8);
    let layers = want(
        r##"[{"kind":"mat","t":102.5,"mat":"brick","masonry":true,"core":true},{"kind":"cavity","t":50,"mat":"air","masonry":true},{"kind":"mat","t":215,"mat":"block","masonry":true,"core":false},{"kind":"mat","t":0,"mat":"zero","masonry":true}]"##,
    );
    let core_only = want(
        r##"[{"kind":"mat","t":100,"mat":"inner","core":true},{"kind":"mat","t":200,"mat":"outer","core":true,"masonry":false},{"kind":"cavity","t":50,"mat":"air","core":true}]"##,
    );
    assert_eq!(
        stringify(&Value::Array(masonry_leaves(&layers))),
        stringify(&want(r##"[{"index":0,"t":102.5,"mat":"brick"},{"index":2,"t":215,"mat":"block"}]"##))
    );
    assert_eq!(
        stringify(&Value::Array(masonry_leaves(&core_only))),
        stringify(&want(r##"[{"index":0,"t":100,"mat":"inner","assumed":true},{"index":1,"t":200,"mat":"outer","assumed":true}]"##))
    );
    assert!(masonry_leaves(&Value::Null).is_empty());
    assert!(masonry_leaves(&want("[]")).is_empty());
    let u1 = want(r##"{"length":215,"width":102.5,"height":65,"waste":3}"##);
    assert_eq!(units_per_area(&u1, 10.0), 5.925925925925926e-05);
    assert_eq!(units_per_area(&want(r##"{"length":0,"height":65}"##), 10.0), 0.0);
    assert_eq!(units_per_area(&u1, 0.0), 7.155635062611807e-05);
    assert_eq!(widths_across(102.5, &u1, 10.0), 1.0);
    assert_eq!(widths_across(215.0, &u1, 10.0), 2.0);
    assert_eq!(widths_across(300.0, &want(r##"{"width":100}"##), 10.0), 3.0);
    assert_eq!(widths_across(100.0, &want(r##"{"width":0}"##), 10.0), 1.0);
    let d1 = want(r##"{"unit":{"length":215,"width":102.5,"height":65,"waste":3},"mortar":{"joint":10,"extra":5}}"##);
    assert_eq!(
        stringify(&masonry_of(&d1, &layers, 10e6, None, 0.0)),
        stringify(&want(
            r##"{"perArea":5.925925925925926e-05,"perM2":59.25925925925926,"perFt2":5.505365333333334,"leaves":[{"index":0,"t":102.5,"mat":"brick","across":1,"units":592.5925925925926,"mortar":184955555.55555558},{"index":2,"t":215,"mat":"block","across":2,"units":1185.1851851851852,"mortar":474911111.1111112}],"unitsNet":1777.7777777777778,"wastePct":3,"wasteFrom":"type","units":1831.1111111111113,"unitsOrder":1832,"mortar":659866666.6666667,"extraPct":5,"allowancePct":0,"assumedLeaves":false}"##
        ))
    );
    let d2 = want(r##"{"unit":{"length":215,"width":102.5,"height":65},"mortar":{"joint":10}}"##);
    let m2 = masonry_of(&d2, &core_only, 2.5e6, Some(&want(r##"{"pct":5}"##)), 2.0);
    assert_eq!(
        stringify(&m2),
        stringify(&want(
            r##"{"perArea":5.925925925925926e-05,"perM2":59.25925925925926,"perFt2":5.505365333333334,"leaves":[{"index":0,"t":100,"mat":"inner","across":1,"units":148.14814814814815,"mortar":38542777.77777778,"assumed":true},{"index":1,"t":200,"mat":"outer","across":2,"units":296.2962962962963,"mortar":77085555.55555557,"assumed":true}],"unitsNet":444.44444444444446,"wastePct":5,"wasteFrom":"method","units":466.6666666666667,"unitsOrder":467,"mortar":115628333.33333334,"extraPct":0,"allowancePct":2,"assumedLeaves":true}"##
        ))
    );
    let m3 = masonry_of(&d2, &want(r##"[{"kind":"mat","t":215,"mat":"block","masonry":true}]"##), 1e6, Some(&want(r##"{"pct":0}"##)), 0.0);
    assert_eq!(
        stringify(&m3),
        stringify(&want(
            r##"{"perArea":5.925925925925926e-05,"perM2":59.25925925925926,"perFt2":5.505365333333334,"leaves":[{"index":0,"t":215,"mat":"block","across":2,"units":118.51851851851852,"mortar":45229629.62962964}],"unitsNet":118.51851851851852,"wastePct":0,"wasteFrom":"none","units":118.51851851851852,"unitsOrder":119,"mortar":45229629.62962964,"extraPct":0,"allowancePct":0,"assumedLeaves":false}"##
        ))
    );
    let d4 = want(r##"{"unit":{"length":215,"height":65},"mortar":{"joint":10}}"##);
    let m4 = masonry_of(&d4, &want(r##"[{"kind":"mat","t":100,"mat":"b","masonry":true}]"##), 1e6, None, 0.0);
    assert_eq!(
        stringify(&m4),
        stringify(&want(
            r##"{"perArea":5.925925925925926e-05,"perM2":59.25925925925926,"perFt2":5.505365333333334,"leaves":[{"index":0,"t":100,"mat":"b","across":1,"units":59.25925925925926,"mortar":null}],"unitsNet":59.25925925925926,"wastePct":0,"wasteFrom":"none","units":59.25925925925926,"unitsOrder":60,"mortar":null,"extraPct":0,"allowancePct":0,"assumedLeaves":false}"##
        ))
    );
    assert!(masonry_of(&want(r##"{"unit":{"height":65},"mortar":{}}"##), &layers, 1e6, None, 0.0).is_null());
    assert_eq!(
        stringify(&masonry_of(&d1, &want("[]"), 1e6, None, 0.0)),
        stringify(&want(
            r##"{"perArea":5.925925925925926e-05,"perM2":59.25925925925926,"perFt2":5.505365333333334,"leaves":[],"unitsNet":0,"wastePct":3,"wasteFrom":"type","units":0,"unitsOrder":0,"mortar":null,"extraPct":5,"allowancePct":0,"assumedLeaves":false}"##
        ))
    );
}
