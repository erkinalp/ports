//! `quantities/rules.js` against the JS module run under node: the rule text, measure (number/list/garbage), wallSide
//! (openings by id, gross given, cut, minArea rules, empty opts), deducts, outlineArea, finishFaces, addMeasures.

use cc_takeoff::jv::stringify;
use cc_takeoff::rules::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_measuring_rules() {
    assert_eq!(RULE_VERSION, 1.0);
    assert_eq!(
        stringify(&rules()),
        stringify(&want(
            r##"{"wall.side":{"id":"wall.side","gross":"the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base).","deductions":"every door, window and other opening in the wall, its width times its height, each opening once.","net":"gross less deductions, never below zero.","text":"Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Deductions: every door, window and other opening in the wall, its width times its height, each opening once. Net: gross less deductions, never below zero."},"floor":{"id":"floor","gross":"the area inside the outline of the floor.","deductions":"every opening and cut-out inside that outline, each once.","net":"gross less deductions, never below zero.","text":"Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero."},"finish.wall":{"id":"finish.wall","gross":"for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area.","deductions":"the same openings as the wall, each once per face.","net":"gross less deductions, never below zero.","text":"Gross: for each finish layer of the wall type, the gross area of the wall face it covers. A finish is a layer of the wall: it is listed here and is not added to the wall area. Deductions: the same openings as the wall, each once per face. Net: gross less deductions, never below zero."},"finish.ceiling":{"id":"finish.ceiling","gross":"the area inside the outline of the ceiling.","deductions":"every cut-out inside that outline, each once.","net":"gross less deductions, never below zero.","text":"Gross: the area inside the outline of the ceiling. Deductions: every cut-out inside that outline, each once. Net: gross less deductions, never below zero."}}"##
        ))
    );
    assert_eq!(
        rule_text("wall.side"),
        "Gross: the area of one face of the wall, its length along the center line times its height (the real face for a wall with a shaped top or base). Deductions: every door, window and other opening in the wall, its width times its height, each opening once. Net: gross less deductions, never below zero."
    );
    assert_eq!(
        rule_text("floor"),
        "Gross: the area inside the outline of the floor. Deductions: every opening and cut-out inside that outline, each once. Net: gross less deductions, never below zero."
    );
    assert_eq!(rule_text("zz"), "");
    assert_eq!(stringify(&measure(&want(r##"10"##), &want(r##"0"##))), stringify(&want(r##"{"gross":10,"deductions":0,"net":10}"##)));
    assert_eq!(stringify(&measure(&want(r##"10"##), &want(r##"3"##))), stringify(&want(r##"{"gross":10,"deductions":3,"net":7}"##)));
    assert_eq!(stringify(&measure(&want(r##"10"##), &want(r##"[2,3,4]"##))), stringify(&want(r##"{"gross":10,"deductions":9,"net":1}"##)));
    assert_eq!(stringify(&measure(&want(r##"5"##), &want(r##"[9]"##))), stringify(&want(r##"{"gross":5,"deductions":5,"net":0}"##)));
    assert_eq!(stringify(&measure(&want(r##"-2"##), &want(r##"3"##))), stringify(&want(r##"{"gross":0,"deductions":0,"net":0}"##)));
    assert_eq!(stringify(&measure(&want(r##""x""##), &want(r##"[1,2]"##))), stringify(&want(r##"{"gross":0,"deductions":0,"net":0}"##)));
    assert_eq!(stringify(&measure(&want(r##"10"##), &want(r##"["a",2]"##))), stringify(&want(r##"{"gross":10,"deductions":2,"net":8}"##)));
    assert_eq!(
        stringify(&wall_side(&want(r##"{"length":5,"height":2.7}"##))),
        stringify(&want(r##"{"gross":13.5,"deductions":0,"net":13.5}"##))
    );
    assert_eq!(
        stringify(&wall_side(&want(
            r##"{"length":5,"height":2.7,"openings":[{"id":"d1","width":1,"height":2},{"id":"w1","width":1.5,"height":1.2},{"id":"d1","width":1,"height":2},{"width":0.8,"height":0.8},{"area":0.5}]}"##
        ))),
        stringify(&want(r##"{"gross":13.5,"deductions":4.9399999999999995,"net":8.56}"##))
    );
    assert_eq!(
        stringify(&wall_side(&want(r##"{"gross":12,"height":2,"openings":[{"width":1,"height":2}]}"##))),
        stringify(&want(r##"{"gross":12,"deductions":2,"net":10}"##))
    );
    assert_eq!(
        stringify(&wall_side(&want(r##"{"length":5,"height":2.7,"openings":[{"width":1,"height":2}],"cut":2}"##))),
        stringify(&want(r##"{"gross":11.5,"deductions":2,"net":9.5,"junctions":2,"deducted":1,"notDeducted":0,"notDeductedArea":0}"##))
    );
    assert_eq!(
        stringify(&wall_side(&want(
            r##"{"length":5,"height":2.7,"openings":[{"width":1,"height":2},{"width":0.3,"height":0.3}],"rule":{"minArea":0.5,"inclusive":false}}"##
        ))),
        stringify(&want(r##"{"gross":13.5,"deductions":2,"net":11.5,"junctions":0,"deducted":1,"notDeducted":1,"notDeductedArea":0.09}"##))
    );
    assert_eq!(
        stringify(&wall_side(&want(
            r##"{"length":5,"height":2.7,"openings":[{"width":1,"height":2},{"width":0.5,"height":1}],"rule":{"minArea":0.5,"inclusive":true}}"##
        ))),
        stringify(&want(r##"{"gross":13.5,"deductions":2,"net":11.5,"junctions":0,"deducted":1,"notDeducted":1,"notDeductedArea":0.5}"##))
    );
    assert_eq!(stringify(&wall_side(&want(r##"{}"##))), stringify(&want(r##"{"gross":0,"deductions":0,"net":0}"##)));
    assert_eq!(
        stringify(&wall_side(&want(
            r##"{"length":0.5,"height":0.5,"openings":[{"width":0.2,"height":0.2}],"rule":{"minArea":0.04,"inclusive":true}}"##
        ))),
        stringify(&want(
            r##"{"gross":0.25,"deductions":0,"net":0.25,"junctions":0,"deducted":0,"notDeducted":1,"notDeductedArea":0.04000000000000001}"##
        ))
    );
    assert_eq!(deducts(0.4, &want(r##"{"minArea":0.5}"##)), false);
    assert_eq!(deducts(0.5, &want(r##"{"minArea":0.5,"inclusive":true}"##)), false);
    assert_eq!(deducts(0.5, &want(r##"{"minArea":0.5,"inclusive":false}"##)), true);
    assert_eq!(deducts(0.50001, &want(r##"{"minArea":0.5}"##)), false);
    assert_eq!(deducts(0.5, &want(r##"null"##)), true);
    assert_eq!(deducts(0.2, &want(r##"{"minArea":0}"##)), true);
    assert_eq!(
        stringify(&outline_area(&want(r##"20"##), &want(r##"[3,4]"##), &want(r##"null"##))),
        stringify(&want(r##"{"gross":20,"deductions":7,"net":13}"##))
    );
    assert_eq!(
        stringify(&outline_area(&want(r##"20"##), &want(r##"5"##), &want(r##"null"##))),
        stringify(&want(r##"{"gross":20,"deductions":5,"net":15}"##))
    );
    assert_eq!(
        stringify(&outline_area(&want(r##"20"##), &want(r##"[0.2,3]"##), &want(r##"{"minArea":0.5,"inclusive":true}"##))),
        stringify(&want(r##"{"gross":20,"deductions":3,"net":17}"##))
    );
    assert_eq!(
        stringify(&outline_area(&want(r##"20"##), &want(r##"[0.2,3]"##), &want(r##"null"##))),
        stringify(&want(r##"{"gross":20,"deductions":3.1999999999999993,"net":16.8}"##))
    );
    assert_eq!(
        stringify(&Value::Array(finish_faces(&want(
            r##"[{"function":"finish","mat":"Paint","materialId":"m1","t":0.005},{"function":"finish","kind":"cavity","mat":"Air","t":0.05},{"function":"structure","core":true,"mat":"Block","materialId":"m2","t":0.19},{"function":"finish","mat":"Plaster","materialId":"m3","t":0.02},{"function":"finish","mat":"NoT","t":0},{"function":"structure","core":true,"mat":"Block2","materialId":"m4","t":0.1},{"function":"other","mat":"x","t":0.01}]"##
        )))),
        stringify(&want(r##"[{"index":0,"mat":"Paint","materialId":"m1","side":"exterior"}]"##))
    );
    assert_eq!(stringify(&Value::Array(finish_faces(&want(r##"[]"##)))), stringify(&want(r##"[]"##)));
    assert_eq!(stringify(&Value::Array(finish_faces(&want(r##"null"##)))), stringify(&want(r##"[]"##)));
    assert_eq!(
        stringify(&Value::Array(finish_faces(&want(r##"[{"function":"finish","mat":5,"materialId":null,"t":0.01}]"##)))),
        stringify(&want(r##"[{"index":0,"mat":"5","materialId":null,"side":"exterior"}]"##))
    );
    assert_eq!(
        stringify(&Value::Array(finish_faces(&want(r##"[{"function":"finish","mat":"M","t":0.01}]"##)))),
        stringify(&want(r##"[{"index":0,"mat":"M","materialId":null,"side":"exterior"}]"##))
    );
    assert_eq!(
        stringify(&add_measures(&want(
            r##"[{"gross":10,"deductions":3,"net":7},{"gross":5,"deductions":0,"net":5},{"gross":2,"deductions":4,"net":0}]"##
        ))),
        stringify(&want(r##"{"gross":17,"deductions":7,"net":12}"##))
    );
    assert_eq!(stringify(&add_measures(&want("[]"))), stringify(&want(r##"{"gross":0,"deductions":0,"net":0}"##)));
    assert_eq!(stringify(&add_measures(&Value::Null)), stringify(&want(r##"{"gross":0,"deductions":0,"net":0}"##)));
}
