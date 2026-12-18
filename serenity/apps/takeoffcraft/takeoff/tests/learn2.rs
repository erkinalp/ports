//! `learn.js` second half against the JS module run under node (Math.random stubbed to a fixed sequence): learnSymbol
//! (new/merged/refusals), symbolUsed, saveSet/saveRepeat (new/replaced), forget/forgetAll, mergeLearn, writeLearn,
//! readLearn (with model.js normalItem; its warnings resolved through the catalogue) and the id minting.

use cc_takeoff::jv::stringify;
use cc_takeoff::learn::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_learn_store_minting_and_file() {
    let seq = [0.11f64, 0.23, 0.37, 0.41, 0.53, 0.67, 0.79, 0.83, 0.97, 0.13, 0.29, 0.31];
    let mut k = 0usize;
    let mut next = || -> f64 {
        let v = seq[k % seq.len()];
        k += 1;
        v
    };
    let at = "2026-12-01T00:00:00Z";
    let mut learn = empty_learn();
    let sym1 = learn_symbol(
        &mut learn,
        &want(
            r##"{"item":{"name":"Stair","color":"#1f77b4","unit":"m"},"tpl":{"w":4,"h":4,"data":[0,0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1,1,0,0,0.5,0.25]},"px":2,"ft":10,"th":0.82,"n":3,"at":"2026-12-01T00:00:00Z"}"##,
        ),
        at,
        &mut next,
    );
    assert_eq!(stringify(&sym1), stringify(&want(r##"{"id":"s13y","merged":false}"##)));
    let sym2 = learn_symbol(
        &mut learn,
        &want(
            r##"{"item":{"name":"stair ","color":"#1f77b4","unit":"m"},"tpl":{"w":4,"h":4,"data":[0,0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1,1,0,0,0.5,0.25]},"px":2,"ft":10,"th":0.8,"n":2,"at":"2026-12-01T00:00:00Z"}"##,
        ),
        at,
        &mut next,
    );
    assert_eq!(stringify(&sym2), stringify(&want(r##"{"id":"s13y","merged":true}"##)));
    let sym3 = learn_symbol(
        &mut learn,
        &want(
            r##"{"item":{"name":"Door ","color":"bad","unit":""},"tpl":{"w":4,"h":4,"data":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]},"px":null,"ft":null,"th":null,"n":1,"at":"2026-12-01T00:00:00Z"}"##,
        ),
        at,
        &mut next,
    );
    assert_eq!(stringify(&sym3), stringify(&want(r##"{"id":"s28a","merged":false}"##)));
    assert!(learn_symbol(&mut learn, &want(r##"{"item":{"name":"X"},"tpl":{"w":4,"h":4,"data":[0,0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1,1,0,0,0.5,0.25]},"px":null,"ft":null,"th":null,"n":0,"at":"2026-12-01T00:00:00Z"}"##), at, &mut next).is_null());
    assert!(
        learn_symbol(
            &mut learn,
            &want(
                r##"{"item":{"name":"X"},"tpl":{"w":2,"h":4,"data":[]},"px":null,"ft":null,"th":null,"n":1,"at":"2026-12-01T00:00:00Z"}"##
            ),
            at,
            &mut next
        )
        .is_null()
    );
    let mut none_learn = Value::Null;
    assert!(learn_symbol(&mut none_learn, &want(r##"{"item":{"name":"X"},"tpl":{"w":4,"h":4,"data":[0,0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1,1,0,0,0.5,0.25]},"px":null,"ft":null,"th":null,"n":1,"at":"2026-12-01T00:00:00Z"}"##), at, &mut next).is_null());
    assert_eq!(
        stringify(&learn["symbols"]),
        stringify(&want(
            r##"[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.8,"found":5,"runs":2,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}]"##
        ))
    );
    let item = want(
        r##"{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}"##,
    );
    let item2 = want(
        r##"{"name":"Door","type":"count","color":"#FF0000","unit":"ea","components":[{"name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}"##,
    );
    let items = Value::Array(vec![item.clone(), item2.clone()]);
    assert_eq!(stringify(&save_set(&mut learn, &Value::from("Kitchen"), &items, at, &mut next)), stringify(&want(r##""k3db""##)));
    assert_eq!(
        stringify(&save_set(&mut learn, &Value::from(" kitchen "), &Value::Array(vec![item.clone()]), at, &mut next)),
        stringify(&want(r##""k3db""##))
    );
    assert_eq!(
        stringify(&save_set(&mut learn, &Value::from("Bath"), &Value::Array(vec![item2.clone()]), at, &mut next)),
        stringify(&want(r##""k4er""##))
    );
    assert!(save_set(&mut learn, &Value::from(""), &items, at, &mut next).is_null());
    assert_eq!(
        stringify(&learn["sets"]),
        stringify(&want(
            r##"[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}]"##
        ))
    );
    let clip = want(r##"{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]}"##);
    assert_eq!(stringify(&save_repeat(&mut learn, &Value::from("Grid"), &clip, at, &mut next)), stringify(&want(r##""r5j2""##)));
    assert_eq!(stringify(&save_repeat(&mut learn, &Value::from("grid"), &clip, at, &mut next)), stringify(&want(r##""r5j2""##)));
    assert_eq!(stringify(&save_repeat(&mut learn, &Value::from("Grid2"), &clip, at, &mut next)), stringify(&want(r##""r6o4""##)));
    assert!(save_repeat(&mut learn, &Value::from(""), &clip, at, &mut next).is_null());
    assert!(save_repeat(&mut learn, &Value::from("NoMarks"), &want(r##"{"marks":[],"items":[]}"##), at, &mut next).is_null());
    assert_eq!(
        stringify(&learn["repeats"]),
        stringify(&want(
            r##"[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]"##
        ))
    );
    assert!(symbol_used(&mut learn, "s13y", 2.0, &Value::from(0.81), Some(at), at));
    assert!(!symbol_used(&mut learn, "s13y", 0.0, &Value::from(0.8), Some(at), at));
    assert!(!symbol_used(&mut learn, "zz", 1.0, &Value::from(0.8), Some(at), at));
    assert_eq!(
        stringify(&learn["symbols"][0]),
        stringify(&want(
            r##"{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}"##
        ))
    );
    let state = want(
        r##"{"files":[{"hash":"b"}],"marks":[{"item":"i1"}],"items":[{"id":"i1","name":"Wall","type":"area","components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}],"given":0}]}"##,
    );
    learn["asm"] = Value::Array(with_job(&learn["asm"], &state, "2026-11-01T00:00:00Z"));
    assert_eq!(
        stringify(&learn),
        stringify(&want(
            r##"{"v":1,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}"##
        ))
    );
    let other = want(
        r##"{"v":1,"symbols":[{"id":"s1","item":{"name":"Stair2"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":2,"ft":null,"th":0.8,"found":1,"runs":1,"at":"","last":""},{"id":"s13y","item":{"name":"Other"},"tpl":{"w":4,"h":4,"ink":"x"},"px":2,"ft":null,"th":0.8,"found":1,"runs":1,"at":"","last":""}],"sets":[{"id":"k9","name":"Kitchen","at":"","items":[]},{"id":"k8","name":"NewSet","at":"","items":[]}],"asm":[{"name":"wall","type":"area","uses":7,"jobs":["j0000000000000001"],"last":"2026-12-05T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}},{"name":"Roof","type":"area","uses":2,"jobs":[],"last":"2026-12-01T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r9","name":"grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":""},{"id":"r8","name":"NewRep","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":""}]}"##,
    );
    let merged = merge_learn(&mut learn, &other);
    assert_eq!(stringify(&merged), stringify(&want(r##"{"symbols":1,"sets":1,"asm":1,"repeats":1}"##)));
    assert_eq!(
        stringify(&learn),
        stringify(&want(
            r##"{"v":1,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s1","item":{"name":"Stair2"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":2,"ft":null,"th":0.8,"found":1,"runs":1,"at":"","last":""}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]},{"id":"k8","name":"NewSet","at":"","items":[]}],"asm":[{"name":"Wall","type":"area","uses":7,"jobs":["je70c2de58aef1b24","j0000000000000001"],"last":"2026-12-05T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}},{"name":"Roof","type":"area","uses":2,"jobs":[],"last":"2026-12-01T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"},{"id":"r8","name":"NewRep","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":""}]}"##
        ))
    );
    let merged_null = merge_learn(&mut learn, &Value::Null);
    assert_eq!(stringify(&merged_null), stringify(&want(r##"{"symbols":0,"sets":0,"asm":0,"repeats":0}"##)));
    assert!(forget(&mut learn, "sets", "k3db"));
    assert!(!forget(&mut learn, "nonsense", "x"));
    assert!(forget(&mut learn, "asm", "area:roof"));
    assert!(forget(&mut learn, "symbols", "s13y"));
    assert_eq!(
        stringify(&learn),
        stringify(&want(
            r##"{"v":1,"symbols":[{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s1","item":{"name":"Stair2"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":2,"ft":null,"th":0.8,"found":1,"runs":1,"at":"","last":""}],"sets":[{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]},{"id":"k8","name":"NewSet","at":"","items":[]}],"asm":[{"name":"Wall","type":"area","uses":7,"jobs":["je70c2de58aef1b24","j0000000000000001"],"last":"2026-12-05T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"},{"id":"r8","name":"NewRep","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":""}]}"##
        ))
    );
    let lbm = want(
        r##"{"v":1,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}"##,
    );
    let off_learn = want(
        r##"{"v":1,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}],"off":true}"##,
    );
    assert_eq!(
        stringify(&write_learn(&lbm, &state, "2026-11-01T00:00:00Z")),
        stringify(&want(
            r##"{"v":1,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&write_learn(&off_learn, &state, "2026-11-01T00:00:00Z")),
        stringify(&want(
            r##"{"v":1,"off":true,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}"##
        ))
    );
    assert_eq!(
        stringify(&write_learn(&off_learn, &Value::Null, "2026-11-01T00:00:00Z")),
        stringify(&want(
            r##"{"v":1,"off":true,"symbols":[{"id":"s13y","item":{"name":"Stair","color":"#1F77B4","unit":"m"},"tpl":{"w":4,"h":4,"ink":"ABozTWaAmbPM5v//AACAQA=="},"px":2,"ft":10,"th":0.81,"found":7,"runs":3,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"},{"id":"s28a","item":{"name":"Door","color":"#1F77B4","unit":"EA"},"tpl":{"w":4,"h":4,"ink":"AAAAAAAAAAAAAAAAAAAAAA=="},"px":1,"ft":null,"th":0.75,"found":1,"runs":1,"at":"2026-12-01T00:00:00Z","last":"2026-12-01T00:00:00Z"}],"sets":[{"id":"k3db","name":"kitchen","at":"2026-12-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k4er","name":"Bath","at":"2026-12-01T00:00:00Z","items":[{"name":"Door","type":"count","color":"#FF0000","unit":"ea","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Leaf","unit":"ea","formula":"1","waste":0,"mat":0,"lab":0}]}]}],"asm":[{"name":"Wall","type":"area","uses":1,"jobs":["je70c2de58aef1b24"],"last":"2026-11-01T00:00:00Z","item":{"name":"Wall","type":"area","heightFt":0,"waste":0,"mat":0,"lab":0,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r5j2","name":"Grid","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":2,"at":"2026-12-01T00:00:00Z"},{"id":"r6o4","name":"Grid2","clip":{"marks":[{"x":1,"y":2}],"items":[{"id":"i1"}]},"uses":1,"at":"2026-12-01T00:00:00Z"}]}"##
        ))
    );
    let rawread = want(
        r##"{"v":1,"off":true,"symbols":[{"id":"s5","item":{"name":"Good","color":"#abcdef","unit":"m2"},"tpl":{"w":4,"h":4,"ink":"gICAgICAgICAgICAgICAgA=="},"px":2,"ft":10,"th":0.9,"found":5,"runs":2,"at":"2026-01-01T00:00:00Z","last":"2026-01-02T00:00:00Z"},{"id":"bad id","item":{"name":"x"},"tpl":{"w":4,"h":4,"ink":"x"},"px":1},"junk",{"id":"s6","item":{"name":"NoTpl"},"tpl":{"w":4,"h":4,"ink":"!!!!"},"px":1}],"sets":[{"id":"k1","name":"Set A","at":"2026-01-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]},{"name":"Bad","type":5},"x"]},"bad",{"id":"k1","name":"Dup","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]},{"id":"k2","name":"Empty","items":[{"name":"no type"}]}],"asm":[{"name":"Wall","type":"area","uses":3,"jobs":["j0000000000000001","j0000000000000001","bad","jzz"],"last":"2026-01-01T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"m2","heightFt":9,"waste":5,"mat":12.5,"lab":20,"conds":["standard"],"components":[{"name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}},{"name":"NoComp","type":"count","uses":1,"jobs":[],"item":{"name":"X","type":"count"}},{"name":"Dup","type":"area","uses":1,"jobs":[]}],"repeats":[{"id":"r1","name":"Grid","clip":{"marks":[{"x":1}],"items":[]},"uses":2,"at":"2026-01-01T00:00:00Z"},{"id":"r2","name":"NoItems","clip":{"marks":[{"x":1}]},"uses":1},{"id":"r3","name":"NoMarks","clip":{"marks":[],"items":[]},"uses":1},{"id":"r1","name":"Dup","clip":{"marks":[{"x":1}],"items":[]},"uses":1}]}"##,
    );
    let r0 = read_learn(&rawread);
    assert_eq!(
        stringify(&r0["learn"]),
        stringify(&want(
            r##"{"v":1,"symbols":[{"id":"s5","item":{"name":"Good","color":"#ABCDEF","unit":"m2"},"tpl":{"w":4,"h":4,"ink":"gICAgICAgICAgICAgICAgA=="},"px":2,"ft":10,"th":0.9,"found":5,"runs":2,"at":"2026-01-01T00:00:00Z","last":"2026-01-02T00:00:00Z"}],"sets":[{"id":"k1","name":"Set A","at":"2026-01-01T00:00:00Z","items":[{"name":"Wall","type":"area","color":"#1F77B4","unit":"SF","heightFt":9,"waste":5,"mat":0,"lab":20,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}]}],"asm":[{"name":"Wall","type":"area","uses":3,"jobs":["j0000000000000001"],"last":"2026-01-01T00:00:00Z","item":{"name":"Wall","type":"area","color":"#1F77B4","unit":"SF","heightFt":9,"waste":5,"mat":0,"lab":20,"components":[{"id":"c1","name":"Board","unit":"m2","formula":"A","waste":0,"mat":1,"lab":2}]}}],"repeats":[{"id":"r1","name":"Grid","clip":{"marks":[{"x":1}],"items":[]},"uses":2,"at":"2026-01-01T00:00:00Z"}],"off":true}"##
        ))
    );
    assert_eq!(r0["warnings"], Value::Array(vec![Value::from(cc_takeoff::i18n::tn("sx.su811.file.dropped", 11.0))]));
    for (inp, idx) in [(Value::Null, 1usize), (want(r##"{"v":0}"##), 2), (want(r##"{"v":9}"##), 3), (want("[]"), 4)] {
        let r = read_learn(&inp);
        assert!(r["learn"].is_null());
        let exp: Vec<Value> = match idx {
            1 => Vec::new(),
            2 | 4 => vec![Value::from(cc_takeoff::i18n::t("sx.su811.file.bad"))],
            _ => vec![Value::from(cc_takeoff::i18n::t("sx.su811.file.newer"))],
        };
        assert_eq!(stringify(&Value::Array(exp)), stringify(&r["warnings"]));
        let _ = idx;
    }
    let mut f2 = empty_learn();
    f2["symbols"] = want(r##"[{"id":"x"}]"##);
    assert_eq!(forget_all(&mut f2), 1.0);
    assert_eq!(stringify(&f2), stringify(&want(r##"{"v":1,"symbols":[],"sets":[],"asm":[],"repeats":[]}"##)));
    let mut none_learn2 = Value::Null;
    assert_eq!(forget_all(&mut none_learn2), 0.0);
}
