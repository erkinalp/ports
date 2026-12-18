//! `quantities/rolls.js` against the JS module run under node: cleanRolls, stripsFor (rooms with a door, windows, a partial-
//! height wall, zones on walls and bands, startEdge, straight and half-drop phases, no rolls) and cutPlan (the full strips
//! then the short pieces, marks at the repeat, the roll_short error, no strips).

use cc_takeoff::jv::stringify;
use cc_takeoff::rolls::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_wallpaper_rolls() {
    assert_eq!(MATCHES.to_vec(), ["none", "straight", "half"]);
    assert_eq!(stringify(&clean_rolls(&want(r##"null"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"[]"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":0,"length":5000}"##))), stringify(&want(r##"null"##)));
    assert_eq!(
        stringify(&clean_rolls(&want(r##"{"width":100,"length":5000}"##))),
        stringify(&want(r##"{"width":100,"length":5000,"repeat":0,"match":"none","trim":0}"##))
    );
    assert_eq!(
        stringify(&clean_rolls(&want(r##"{"width":100,"length":5000,"match":"half","repeat":530,"trim":10}"##))),
        stringify(&want(r##"{"width":100,"length":5000,"repeat":530,"match":"half","trim":10}"##))
    );
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":100,"length":5000,"match":"x"}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":1000000,"length":5000}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":100,"length":1000000000}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":100,"length":5000,"repeat":-1}"##))), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&clean_rolls(&want(r##"{"width":100,"length":5000,"trim":1000000}"##))), stringify(&want(r##"null"##)));
    let room = want(
        r##"{"key":"r1","height":2700,"edges":[{"wall":"w1","length":3000,"openings":[]},{"wall":"w2","length":2500,"openings":[{"offset":800,"width":900,"sill":0,"height":2100,"door":true},{"offset":1500,"width":600,"sill":300,"height":200}]},{"wall":"w3","length":3500,"openings":[{"offset":1000,"width":1200,"sill":900,"height":1200}]},{"wall":"w4","length":2000,"height":2400,"openings":[]}]}"##,
    );
    let fin = want(r##"{"rolls":{"width":530,"length":10000,"repeat":640,"match":"straight","trim":20}}"##);
    let fin_half = want(r##"{"rolls":{"width":530,"length":10000,"repeat":640,"match":"half","trim":20}}"##);
    let fin_none = want(r##"{"rolls":{"width":530,"length":10000,"repeat":0,"match":"none","trim":20}}"##);
    let zones = want("[]");
    let a = strips_for(&room, &fin, 0.0, &zones);
    assert_eq!(
        stringify(&a),
        stringify(&want(
            r##"{"strips":[{"col":0,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":1,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":2,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":3,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":4,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":5,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":6,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":7,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":8,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":9,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":10,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":11,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":12,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":13,"room":"r1","wall":"w3","phase":0,"kind":"above","length":620},{"col":13,"room":"r1","wall":"w3","phase":0,"kind":"below","length":920},{"col":14,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":15,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":16,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":17,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":18,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":19,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":20,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420}],"columns":21,"short":2}"##
        ))
    );
    assert_eq!(
        stringify(&strips_for(&room, &fin, 2.0, &zones)),
        stringify(&want(
            r##"{"strips":[{"col":0,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":1,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":2,"room":"r1","wall":"w3","phase":0,"kind":"above","length":620},{"col":2,"room":"r1","wall":"w3","phase":0,"kind":"below","length":920},{"col":3,"room":"r1","wall":"w3","phase":0,"kind":"above","length":620},{"col":3,"room":"r1","wall":"w3","phase":0,"kind":"below","length":920},{"col":4,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":5,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":6,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":7,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":8,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":9,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":10,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":11,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":12,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":13,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":14,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":15,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":16,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":17,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":18,"room":"r1","wall":"w2","phase":0,"kind":"above","length":620},{"col":19,"room":"r1","wall":"w2","phase":0,"kind":"above","length":2220},{"col":19,"room":"r1","wall":"w2","phase":0,"kind":"below","length":320},{"col":20,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720}],"columns":21,"short":7}"##
        ))
    );
    assert_eq!(
        stringify(&strips_for(&room, &fin_half, 0.0, &want(r##"[{"from":0,"to":2700,"walls":["w2"]}]"##))),
        stringify(&want(
            r##"{"strips":[{"col":0,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":1,"room":"r1","wall":"w1","phase":1,"kind":"full","length":2720},{"col":2,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":3,"room":"r1","wall":"w1","phase":1,"kind":"full","length":2720},{"col":4,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":5,"room":"r1","wall":"w1","phase":1,"kind":"full","length":2720},{"col":6,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":7,"room":"r1","wall":"w3","phase":1,"kind":"full","length":2720},{"col":8,"room":"r1","wall":"w3","phase":0,"kind":"above","length":620},{"col":8,"room":"r1","wall":"w3","phase":0,"kind":"below","length":920},{"col":9,"room":"r1","wall":"w3","phase":1,"kind":"above","length":620},{"col":9,"room":"r1","wall":"w3","phase":1,"kind":"below","length":920},{"col":10,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":11,"room":"r1","wall":"w3","phase":1,"kind":"full","length":2720},{"col":12,"room":"r1","wall":"w3","phase":0,"kind":"full","length":2720},{"col":13,"room":"r1","wall":"w4","phase":1,"kind":"full","length":2420},{"col":14,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":15,"room":"r1","wall":"w4","phase":1,"kind":"full","length":2420},{"col":16,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420}],"columns":17,"short":4}"##
        ))
    );
    assert_eq!(
        stringify(&strips_for(&room, &fin_none, 0.0, &want(r##"[{"from":900,"to":2700,"walls":["w3"]}]"##))),
        stringify(&want(
            r##"{"strips":[{"col":0,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":1,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":2,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":3,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":4,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":5,"room":"r1","wall":"w1","phase":0,"kind":"full","length":2720},{"col":6,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":7,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":8,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":9,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":10,"room":"r1","wall":"w2","phase":0,"kind":"full","length":2720},{"col":11,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":12,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":13,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":14,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":15,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":16,"room":"r1","wall":"w3","phase":0,"kind":"full","length":920},{"col":17,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":18,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":19,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420},{"col":20,"room":"r1","wall":"w4","phase":0,"kind":"full","length":2420}],"columns":21,"short":0}"##
        ))
    );
    assert_eq!(
        stringify(&strips_for(&room, &fin, 0.0, &want(r##"[{"from":1000,"to":2700}]"##))),
        stringify(&want(
            r##"{"strips":[{"col":0,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":1,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":2,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":3,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":4,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":5,"room":"r1","wall":"w1","phase":0,"kind":"full","length":1020},{"col":6,"room":"r1","wall":"w2","phase":0,"kind":"full","length":1020},{"col":7,"room":"r1","wall":"w2","phase":0,"kind":"full","length":1020},{"col":8,"room":"r1","wall":"w2","phase":0,"kind":"full","length":1020},{"col":9,"room":"r1","wall":"w2","phase":0,"kind":"full","length":1020},{"col":10,"room":"r1","wall":"w2","phase":0,"kind":"full","length":1020},{"col":11,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":12,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":13,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":14,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":15,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":16,"room":"r1","wall":"w3","phase":0,"kind":"full","length":1020},{"col":17,"room":"r1","wall":"w4","phase":0,"kind":"full","length":1020},{"col":18,"room":"r1","wall":"w4","phase":0,"kind":"full","length":1020},{"col":19,"room":"r1","wall":"w4","phase":0,"kind":"full","length":1020},{"col":20,"room":"r1","wall":"w4","phase":0,"kind":"full","length":1020}],"columns":21,"short":0}"##
        ))
    );
    assert_eq!(stringify(&strips_for(&room, &want("{}"), 0.0, &zones)), stringify(&want(r##"{"strips":[],"columns":0,"short":0}"##)));
    assert_eq!(
        stringify(&strips_for(&want(r##"{"key":"r2","height":2500,"edges":[]}"##), &fin, 0.0, &zones)),
        stringify(&want(r##"{"strips":[],"columns":0,"short":0}"##))
    );
    let a_strips = &a["strips"];
    let c_strips = strips_for(&room, &fin_half, 0.0, &want(r##"[{"from":0,"to":2700,"walls":["w2"]}]"##))["strips"].clone();
    assert_eq!(
        stringify(&cut_plan(a_strips, &fin["rolls"])),
        stringify(&want(
            r##"{"ok":true,"rolls":[{"n":1,"pieces":[{"strip":0,"label":"1","room":"r1","wall":"w1","kind":"full","length":2720,"at":0},{"strip":1,"label":"2","room":"r1","wall":"w1","kind":"full","length":2720,"at":3200},{"strip":2,"label":"3","room":"r1","wall":"w1","kind":"full","length":2720,"at":6400}],"left":880},{"n":2,"pieces":[{"strip":3,"label":"4","room":"r1","wall":"w1","kind":"full","length":2720,"at":0},{"strip":4,"label":"5","room":"r1","wall":"w1","kind":"full","length":2720,"at":3200},{"strip":5,"label":"6","room":"r1","wall":"w1","kind":"full","length":2720,"at":6400}],"left":880},{"n":3,"pieces":[{"strip":6,"label":"7","room":"r1","wall":"w2","kind":"full","length":2720,"at":0},{"strip":7,"label":"8","room":"r1","wall":"w2","kind":"full","length":2720,"at":3200},{"strip":8,"label":"9","room":"r1","wall":"w2","kind":"full","length":2720,"at":6400}],"left":880},{"n":4,"pieces":[{"strip":9,"label":"10","room":"r1","wall":"w2","kind":"full","length":2720,"at":0},{"strip":10,"label":"11","room":"r1","wall":"w2","kind":"full","length":2720,"at":3200},{"strip":11,"label":"12","room":"r1","wall":"w3","kind":"full","length":2720,"at":6400}],"left":880},{"n":5,"pieces":[{"strip":12,"label":"13","room":"r1","wall":"w3","kind":"full","length":2720,"at":0},{"strip":14,"label":"15","room":"r1","wall":"w3","kind":"full","length":2720,"at":3200},{"strip":15,"label":"16","room":"r1","wall":"w3","kind":"full","length":2720,"at":6400}],"left":880},{"n":6,"pieces":[{"strip":16,"label":"17","room":"r1","wall":"w3","kind":"full","length":2720,"at":0},{"strip":17,"label":"18","room":"r1","wall":"w4","kind":"full","length":2420,"at":3200},{"strip":18,"label":"19","room":"r1","wall":"w4","kind":"full","length":2420,"at":5760},{"strip":13,"label":"14 ↑","room":"r1","wall":"w3","kind":"above","length":620,"at":8320},{"strip":13,"label":"14 ↓","room":"r1","wall":"w3","kind":"below","length":920,"at":8960}],"left":120},{"n":7,"pieces":[{"strip":19,"label":"20","room":"r1","wall":"w4","kind":"full","length":2420,"at":0},{"strip":20,"label":"21","room":"r1","wall":"w4","kind":"full","length":2420,"at":2560}],"left":5020}],"count":7,"used":54740,"waste":15260,"wastePct":21.8}"##
        ))
    );
    assert_eq!(
        stringify(&cut_plan(&c_strips, &fin_half["rolls"])),
        stringify(&want(
            r##"{"ok":true,"rolls":[{"n":1,"pieces":[{"strip":0,"label":"1","room":"r1","wall":"w1","kind":"full","length":2720,"at":0},{"strip":1,"label":"2","room":"r1","wall":"w1","kind":"full","length":2720,"at":2880},{"strip":2,"label":"3","room":"r1","wall":"w1","kind":"full","length":2720,"at":5760},{"strip":8,"label":"9 ↑","room":"r1","wall":"w3","kind":"above","length":620,"at":8960}],"left":420},{"n":2,"pieces":[{"strip":3,"label":"4","room":"r1","wall":"w1","kind":"full","length":2720,"at":320},{"strip":4,"label":"5","room":"r1","wall":"w1","kind":"full","length":2720,"at":3200},{"strip":5,"label":"6","room":"r1","wall":"w1","kind":"full","length":2720,"at":6080},{"strip":8,"label":"9 ↓","room":"r1","wall":"w3","kind":"below","length":920,"at":8960}],"left":120},{"n":3,"pieces":[{"strip":6,"label":"7","room":"r1","wall":"w3","kind":"full","length":2720,"at":0},{"strip":7,"label":"8","room":"r1","wall":"w3","kind":"full","length":2720,"at":2880},{"strip":10,"label":"11","room":"r1","wall":"w3","kind":"full","length":2720,"at":5760},{"strip":9,"label":"10 ↑","room":"r1","wall":"w3","kind":"above","length":620,"at":8640}],"left":740},{"n":4,"pieces":[{"strip":11,"label":"12","room":"r1","wall":"w3","kind":"full","length":2720,"at":320},{"strip":12,"label":"13","room":"r1","wall":"w3","kind":"full","length":2720,"at":3200},{"strip":13,"label":"14","room":"r1","wall":"w4","kind":"full","length":2420,"at":6080},{"strip":9,"label":"10 ↓","room":"r1","wall":"w3","kind":"below","length":920,"at":8640}],"left":440},{"n":5,"pieces":[{"strip":14,"label":"15","room":"r1","wall":"w4","kind":"full","length":2420,"at":0},{"strip":15,"label":"16","room":"r1","wall":"w4","kind":"full","length":2420,"at":2880},{"strip":16,"label":"17","room":"r1","wall":"w4","kind":"full","length":2420,"at":5760}],"left":1820}],"count":5,"used":42680,"waste":7320,"wastePct":14.64}"##
        ))
    );
    assert_eq!(
        stringify(&cut_plan(&c_strips, &want(r##"{"width":530,"length":600,"repeat":640,"match":"straight","trim":20}"##))),
        stringify(&want(r##"{"ok":false,"error":{"code":"roll_short","need":2720,"have":600}}"##))
    );
    assert_eq!(
        stringify(&cut_plan(&want("[]"), &fin["rolls"])),
        stringify(&want(r##"{"ok":true,"rolls":[],"count":0,"used":0,"waste":0,"wastePct":0}"##))
    );
}
