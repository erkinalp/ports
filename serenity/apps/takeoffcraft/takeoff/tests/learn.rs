//! `learn.js` (the deterministic half) against the JS module run under node: the constants, emptyLearn/learnedCount,
//! toBase64/fromBase64, packTemplate/unpackTemplate, templateNcc, setItem, setPlan, jobKey, usedAssemblies, withJob,
//! rankAssemblies, learnedRows, asmId, searchScales and repeatUsed.

use cc_takeoff::jv::stringify;
use cc_takeoff::learn::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_learn_store() {
    assert_eq!(LEARN_VERSION, 1.0);
    assert_eq!(SAME_SYMBOL, 0.9);
    assert_eq!(KINDS.to_vec(), ["symbols", "sets", "asm", "repeats"]);
    assert_eq!(
        (
            LIM_SYMBOLS,
            LIM_SETS,
            LIM_SET_ITEMS,
            LIM_ASM,
            LIM_JOBS,
            LIM_REPEATS,
            LIM_REPEAT_MARKS,
            LIM_REPEAT_BYTES,
            LIM_TPL_MAX,
            LIM_TPL_MIN,
            LIM_NAME
        ),
        (100, 50, 500, 500, 200, 50, 2000, 524288, 160, 4, 200)
    );
    assert_eq!(stringify(&empty_learn()), stringify(&want(r##"{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[]}"##)));
    assert_eq!(learned_count(&empty_learn()), 0.0);
    assert_eq!(learned_count(&want(r##"{"symbols":[1],"sets":[1,2],"asm":[1],"repeats":[]}"##)), 4.0);
    assert_eq!(learned_count(&Value::Null), 0.0);
    assert_eq!(to_base64(&[]), "");
    assert_eq!(to_base64(&[65]), "QQ==");
    assert_eq!(to_base64(&[65, 66]), "QUI=");
    assert_eq!(to_base64(&[65, 66, 67]), "QUJD");
    assert_eq!(to_base64(&[255, 0, 128, 1]), "/wCAAQ==");
    assert_eq!(from_base64(""), Some(Vec::new()));
    assert_eq!(from_base64("QQ=="), Some(vec![65]));
    assert_eq!(from_base64("QUJD"), Some(vec![65, 66, 67]));
    assert_eq!(from_base64("abc"), None);
    assert_eq!(from_base64("ab=c"), None);
    assert_eq!(from_base64("QUJDRA=="), Some(vec![65, 66, 67, 68]));
    let tpl = want(r##"{"w":2,"h":2,"data":[0,0.5,1,0.25]}"##);
    let packed = pack_template(&tpl);
    assert_eq!(stringify(&packed), stringify(&want(r##"{"w":2,"h":2,"ink":"AID/QA=="}"##)));
    assert!(unpack_template(&packed).is_null());
    assert!(unpack_template(&want(r##"{"w":3,"h":3,"ink":"AAAA"}"##)).is_null());
    assert!(unpack_template(&Value::Null).is_null());
    assert!(unpack_template(&want(r##"{"w":2,"h":2,"ink":"!!!!"}"##)).is_null());
    let tpl4 = want(r##"{"w":4,"h":4,"data":[0,0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1,1,0,0,0.5,0.25]}"##);
    let un = unpack_template(&pack_template(&tpl4));
    assert_eq!(un["w"].as_f64(), Some(4.0));
    assert_eq!(un["h"].as_f64(), Some(4.0));
    let t2 = want(r##"{"w":2,"h":2,"data":[1,1,0,0]}"##);
    let t3 = want(r##"{"w":2,"h":2,"data":[0,0,0,0]}"##);
    assert_eq!(template_ncc(&tpl, &tpl), 1.0);
    assert!((template_ncc(&tpl, &t2) - -0.50709255283711).abs() < 1e-12);
    assert_eq!(template_ncc(&tpl, &t3), 0.0);
    assert_eq!(template_ncc(&want(r##"{"w":3,"h":1,"data":[0,0.5,1]}"##), &tpl), 1.0);
    let item = want(
        r##"{"id":"it1","name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"crew":["A"],"csi":["09 21 00"],"pitch":3,"slope":0.5,"thickFt":0.125,"baseFt":0,"headFt":8,"backout":{"a":1},"components":[{"id":"x","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2},{"name":"Tape","unit":"m","formula":"L*2","waste":5,"mat":0.1,"lab":0.2}],"marks":[1,2]}"##,
    );
    assert_eq!(
        stringify(&set_item(&item)),
        stringify(&want(
            r##"{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"crew":["A"],"csi":["09 21 00"],"pitch":3,"slope":0.5,"thickFt":0.125,"baseFt":0,"headFt":8,"backout":{"a":1},"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2},{"id":"c2","name":"Tape","unit":"m","formula":"L*2","waste":5,"mat":0.1,"lab":0.2}]}"##
        ))
    );
    assert_eq!(
        stringify(&set_item(&want(r##"{"name":"X","type":"linear","color":"#fff","unit":"m"}"##))),
        stringify(&want(
            r##"{"name":"X","type":"linear","color":"#fff","unit":"m","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[]}"##
        ))
    );
    let setv = want(
        r##"{"id":"k1","name":"Set","at":"2026-01-01T10:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"crew":["A"],"csi":["09 21 00"],"pitch":3,"slope":0.5,"thickFt":0.125,"baseFt":0,"headFt":8,"backout":{"a":1},"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2},{"id":"c2","name":"Tape","unit":"m","formula":"L*2","waste":5,"mat":0.1,"lab":0.2}]}]}"##,
    );
    assert_eq!(
        stringify(&set_plan(
            &setv,
            &want(
                r##"[{"id":"it1","name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"crew":["A"],"csi":["09 21 00"],"pitch":3,"slope":0.5,"thickFt":0.125,"baseFt":0,"headFt":8,"backout":{"a":1},"components":[{"id":"x","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2},{"name":"Tape","unit":"m","formula":"L*2","waste":5,"mat":0.1,"lab":0.2}],"marks":[1,2]}]"##
            )
        )),
        stringify(&want(r##"{"add":[],"have":["Wall"]}"##))
    );
    assert_eq!(
        stringify(&set_plan(&setv, &want(r##"[{"name":"wall","type":"area"}]"##))),
        stringify(&want(r##"{"add":[],"have":["Wall"]}"##))
    );
    assert_eq!(
        stringify(&set_plan(&setv, &want("[]"))),
        stringify(&want(
            r##"{"add":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"crew":["A"],"csi":["09 21 00"],"pitch":3,"slope":0.5,"thickFt":0.125,"baseFt":0,"headFt":8,"backout":{"a":1},"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2},{"id":"c2","name":"Tape","unit":"m","formula":"L*2","waste":5,"mat":0.1,"lab":0.2}]}],"have":[]}"##
        ))
    );
    assert_eq!(job_key(&want(r##"{"files":[{"hash":"b"},{"hash":"a"},{"hash":"a"},{"x":1}]}"##)), "j6f13315d2f7444d4");
    assert_eq!(job_key(&want(r##"{"files":[]}"##)), "");
    assert_eq!(job_key(&Value::Null), "");
    assert_eq!(job_key(&want(r##"{"files":[{"hash":"zz"}]}"##)), "j5767fb755e0dd6d4");
    let state = want(
        r##"{"files":[{"hash":"b"},{"hash":"a"}],"marks":[{"item":"i1"}],"items":[{"id":"i1","name":"Wall","type":"area","components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}],"given":0},{"id":"i2","name":"New","type":"count","given":3,"components":[{"name":"A","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]},{"id":"i3","name":"NoParts","type":"count","given":3},{"id":"i4","name":"Fixed","type":"fixed","qty":2,"components":[{"name":"B","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}"##,
    );
    assert_eq!(
        stringify(&Value::Array(used_assemblies(&state).into_iter().map(|i| i["id"].clone()).collect())),
        stringify(&want(r##"["i1","i2","i4"]"##))
    );
    let learn = want(
        r##"{"v":1,"symbols":[],"sets":[],"asm":[{"name":"Wall","type":"area","uses":5,"jobs":["j1"],"last":"2026-01-01T00:00:00Z","item":{}},{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}},{"name":"Ceiling","type":"area","uses":2,"jobs":[],"last":"2026-03-01T00:00:00Z","item":{}}],"repeats":[]}"##,
    );
    let at = "2026-12-01T00:00:00Z";
    assert_eq!(
        stringify(&Value::Array(with_job(&learn["asm"], &state, at))),
        stringify(&want(
            r##"[{"name":"Wall","type":"area","uses":6,"jobs":["j1","j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}},{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}},{"name":"Ceiling","type":"area","uses":2,"jobs":[],"last":"2026-03-01T00:00:00Z","item":{}},{"name":"New","type":"count","uses":1,"jobs":["j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"New","type":"count","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"A","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}},{"name":"Fixed","type":"fixed","uses":1,"jobs":["j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"Fixed","type":"fixed","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"B","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(with_job(&want("[]"), &state, at))),
        stringify(&want(
            r##"[{"name":"Wall","type":"area","uses":1,"jobs":["j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}},{"name":"New","type":"count","uses":1,"jobs":["j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"New","type":"count","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"A","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}},{"name":"Fixed","type":"fixed","uses":1,"jobs":["j294c7dd65ee3c914"],"last":"2026-12-01T00:00:00Z","item":{"name":"Fixed","type":"fixed","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"B","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(with_job(&learn["asm"], &want(r##"{"files":[]}"##), at))),
        stringify(&want(
            r##"[{"name":"Wall","type":"area","uses":5,"jobs":["j1"],"last":"2026-01-01T00:00:00Z","item":{}},{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}},{"name":"Ceiling","type":"area","uses":2,"jobs":[],"last":"2026-03-01T00:00:00Z","item":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(rank_assemblies(&learn, &want("{}"), at))),
        stringify(&want(
            r##"[{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}},{"name":"Wall","type":"area","uses":5,"jobs":["j1"],"last":"2026-01-01T00:00:00Z","item":{}},{"name":"Ceiling","type":"area","uses":2,"jobs":[],"last":"2026-03-01T00:00:00Z","item":{}}]"##
        ))
    );
    assert_eq!(
        stringify(&Value::Array(rank_assemblies(&learn, &want(r##"{"q":"a"}"##), at))),
        stringify(&want(r##"[{"name":"Wall","type":"area","uses":5,"jobs":["j1"],"last":"2026-01-01T00:00:00Z","item":{}}]"##))
    );
    assert_eq!(
        stringify(&Value::Array(rank_assemblies(&learn, &want(r##"{"type":"count"}"##), at))),
        stringify(&want(r##"[{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}}]"##))
    );
    assert_eq!(
        stringify(&Value::Array(rank_assemblies(&learn, &want(r##"{"limit":1}"##), at))),
        stringify(&want(r##"[{"name":"Door","type":"count","uses":5,"jobs":[],"last":"2026-02-01T00:00:00Z","item":{}}]"##))
    );
    assert!(rank_assemblies(&Value::Null, &want("{}"), at).is_empty());
    let rows_in = want(
        r##"{"v":1,"symbols":[{"id":"s1","item":{"name":"Stair"},"tpl":{},"px":1,"ft":null,"th":0.8,"found":12,"runs":3,"at":"2026-01-01T00:00:00Z","last":"2026-02-01T00:00:00Z"}],"sets":[{"id":"k1","name":"Kitchen","at":"2026-01-02T00:00:00Z","items":[1,2,3]}],"asm":[{"name":"Wall","type":"area","uses":5,"jobs":["j1"],"last":"2026-01-01T00:00:00Z","item":{"components":[{"name":"A"},{"name":"B"}]}}],"repeats":[{"id":"r1","name":"Grid","clip":{"marks":[1,2,3,4]},"uses":2,"at":"2026-01-03T00:00:00Z"}]}"##,
    );
    assert_eq!(
        stringify(&Value::Array(learned_rows(&rows_in))),
        stringify(&want(
            r##"[{"kind":"symbols","id":"s1","name":"Stair","detail":{"found":12,"runs":3,"th":80,"at":"2026-01-01T00:00:00Z","last":"2026-02-01T00:00:00Z"}},{"kind":"sets","id":"k1","name":"Kitchen","detail":{"n":3,"at":"2026-01-02T00:00:00Z"}},{"kind":"asm","id":"area:wall","name":"Wall","detail":{"uses":5,"type":"area","parts":2,"last":"2026-01-01T00:00:00Z"}},{"kind":"repeats","id":"r1","name":"Grid","detail":{"n":4,"uses":2,"at":"2026-01-03T00:00:00Z"}}]"##
        ))
    );
    assert!(learned_rows(&Value::Null).is_empty());
    assert_eq!(asm_id(&want(r##"{"type":"area","name":"Wall"}"##)), "area:wall");
    assert_eq!(asm_id(&want(r##"{"type":"count","name":"Door "}"##)), "count:door ");
    assert_eq!(search_scales(&want(r##"{"px":2,"ft":10}"##), 5.0), vec![1.0, 2.0]);
    assert_eq!(search_scales(&want(r##"{"px":2,"ft":10}"##), 10.05), vec![2.0]);
    assert_eq!(search_scales(&want(r##"{"px":2,"ft":null}"##), 5.0), vec![2.0]);
    assert_eq!(search_scales(&want(r##"{"px":2,"ft":0}"##), 5.0), vec![2.0]);
    let mut l2 = want(
        r##"{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[{"id":"r1","name":"Grid","clip":{"marks":[]},"uses":1,"at":"2026-01-01T00:00:00Z"}]}"##,
    );
    assert!(repeat_used(&mut l2, "r1", "2026-05-01T00:00:00Z"));
    assert_eq!(
        stringify(&l2["repeats"][0]),
        stringify(&want(r##"{"id":"r1","name":"Grid","clip":{"marks":[]},"uses":2,"at":"2026-05-01T00:00:00Z"}"##))
    );
    assert!(!repeat_used(&mut l2, "zz", "2026-05-01T00:00:00Z"));
}
