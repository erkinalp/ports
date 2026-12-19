//! `tables/signoff.js` against the JS module run under node: the constants, fingerprint (lines with garbage numbers, an
//! empty list, a null list), makeSignoff (the tidy fields, ISO time from Z and offset and date-only forms, every
//! refusal, the missing count coercion, -0 total), cleanSignoff (round trip, wrong format, bad print, empty name,
//! bad lines counts) and holds.

use cc_markup::json::stringify;
use cc_markup::tables_signoff::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_table_signoff() {
    assert_eq!(FORMAT, "cc-signoff");
    assert_eq!(VERSION, 1.0);
    let lines = want(
        r##"[{"key":"a","name":"Wall","qty":12.345678901234567,"unit":"m2","waste":0.05,"mat":2.5,"lab":1.2345678901234567,"total":3.75},{"key":"b","name":"Floor","qty":5,"unit":"m2","total":10.5},{"key":"c"}]"##,
    );
    assert_eq!(fingerprint(&lines, &want("25.5")), "8d9016f9c3d12c6b");
    assert_eq!(fingerprint(&want("[]"), &want("0")), "2824ca615fafc2f3");
    assert_eq!(fingerprint(&lines, &want("0")), "f8e54cedfea4e18b");
    assert_eq!(fingerprint(&Value::Null, &want("1")), "242702ac23b33616");
    assert_eq!(
        stringify(&make_signoff(&want(
            r##"{"by":"  A. Person\u0001 ","role":"Engineer ","at":"2026-12-15T10:00:00Z","total":25.5,"currency":" EUR ","lines":[{"key":"a","name":"Wall","qty":12.345678901234567,"unit":"m2","waste":0.05,"mat":2.5,"lab":1.2345678901234567,"total":3.75},{"key":"b","name":"Floor","qty":5,"unit":"m2","total":10.5},{"key":"c"}],"missing":"2"}"##
        ))),
        stringify(&want(
            r##"{"ok":true,"signoff":{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}}"##
        ))
    );
    assert_eq!(
        stringify(&make_signoff(&want(r##"{"by":"","at":"2026-12-15T10:00:00Z","total":1}"##))),
        stringify(&want(r##"{"ok":false,"error":"name"}"##))
    );
    assert_eq!(
        stringify(&make_signoff(&want(r##"{"by":"X","at":"not a date","total":1}"##))),
        stringify(&want(r##"{"ok":false,"error":"when"}"##))
    );
    assert_eq!(
        stringify(&make_signoff(&want(r##"{"by":"X","at":"2026-12-15T10:00:00Z","total":"x"}"##))),
        stringify(&want(r##"{"ok":false,"error":"total"}"##))
    );
    assert_eq!(
        stringify(&make_signoff(&want(r##"{"by":"X","at":"2026-12-15","total":2,"missing":1.6}"##))),
        stringify(&want(
            r##"{"ok":true,"signoff":{"format":"cc-signoff","version":1,"by":"X","role":"","at":"2026-12-15T00:00:00.000Z","total":2,"currency":"","lines":0,"missing":2,"print":"e41fe22763b5d96d"}}"##
        ))
    );
    assert_eq!(
        stringify(&make_signoff(&want(r##"{"by":"X","at":"2026-12-15T10:00:00+02:30","total":-0.0,"missing":"x"}"##))),
        stringify(&want(
            r##"{"ok":true,"signoff":{"format":"cc-signoff","version":1,"by":"X","role":"","at":"2026-12-15T07:30:00.000Z","total":0,"currency":"","lines":0,"missing":0,"print":"2824ca615fafc2f3"}}"##
        ))
    );
    let sg = want(
        r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##,
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))
    );
    assert_eq!(stringify(&clean_signoff(&want(r##"null"##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"x","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(r##"null"##))
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"abc"}"##
        ))),
        stringify(&want(r##"null"##))
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(r##"null"##))
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":-5,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":0,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":1000000000,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":0,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))
    );
    assert_eq!(
        stringify(&clean_signoff(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":2.5,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))),
        stringify(&want(
            r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":0,"missing":2,"print":"8d9016f9c3d12c6b"}"##
        ))
    );
    let sg = want(
        r##"{"format":"cc-signoff","version":1,"by":"A. Person","role":"Engineer","at":"2026-12-15T10:00:00.000Z","total":25.5,"currency":"EUR","lines":3,"missing":2,"print":"8d9016f9c3d12c6b"}"##,
    );
    assert!(holds(&sg, &lines, &want("25.5")));
    assert!(!holds(&sg, &lines, &want("26")));
    assert!(!holds(&Value::Null, &lines, &want("25.5")));
    assert!(!holds(&sg, &want("[]"), &want("25.5")));
}
