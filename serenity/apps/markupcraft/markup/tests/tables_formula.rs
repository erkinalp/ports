//! `tables/formula.js` against the JS module run under node: the formula columns (types, powers, units, rounded,
//! min/max, if, chained formulas, bool columns as Y/N words, the bad formulas' words and errors), the cleaned
//! formulas (ids, labels, loops, limits), checkFormula, namesOf and describeError.

use cc_markup::js::num_to_string as num_str;
use cc_markup::json::stringify;
use cc_markup::tables_formula::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}
fn fmt(kind: &str, n: f64) -> Option<String> {
    match kind {
        "length" => Some(format!("{:.1} mm", n)),
        "area" => Some(format!("{:.0} mm²", n)),
        "count" => Some(num_str(n)),
        _ => None,
    }
}

#[test]
fn the_formula_columns() {
    let table = want(
        r##"{"key":"t","title":"T","head":["Item","Width (mm)","Height (mm)","Qty","Area (m²)"],"cols":[{"id":"item","kind":"text"},{"id":"w","kind":"length"},{"id":"h","kind":"length"},{"id":"q","kind":"count"},{"id":"a","kind":"area"}],"rows":[["Door","900","2100","2","1.89"],["Window","1200","1500","4","1.8"],["Post","100","3000","1","0.3"]],"vals":[[null,900,2100,2,1.89],[null,1200,1500,4,1.8],[null,100,3000,1,0.3]],"ids":[["e1"],["e2"],["e3"]],"total":["Total","","","7","3.99"],"totalVals":[null,null,null,7,3.99]}"##,
    );
    let words = json!({ "yes": "Y", "no": "N", "zero": "div 0", "error": "bad", "units": "unit clash", "value": "not a number" });
    let f1 = want(
        r##"[{"id":"perim","label":"Perimeter","expr":"(w + h) * 2","unit":"mm","decimals":0},{"label":"Wall area","expr":"w * h","unit":"m"},{"label":"Tall","expr":"if(q > 1, \"yes\", \"no\")"},{"label":"Many","expr":"q > 1"},{"label":"Width (m)","expr":"w / 1000","unit":"mm","decimals":2},{"label":"Check","expr":"round(w / 3, 1)","unit":"mm"},{"label":"Pick","expr":"min(w, h) + 1","unit":"mm"},{"label":"Loop","expr":"Loop + 1"},{"label":"Units","expr":"w + q"},{"label":"Power","expr":"w * w * w * w"},{"label":"Zero","expr":"w / 0"},{"label":"Words","expr":"w + \"x\""},{"label":"Extra1","expr":"w"},{"label":"Extra2","expr":"w"}]"##,
    );
    let got = with_formulas(&table, &f1, &fmt, Some(&words)).unwrap_or(Value::Null);
    assert_eq!(
        stringify(&got),
        stringify(&want(
            r##"{"table":{"key":"t","title":"T","head":["Item","Width (mm)","Height (mm)","Qty","Area (m²)","Perimeter","Wall area","Tall","Many","Width (m)","Check","Pick","Loop","Units","Power","Zero","Words"],"cols":[{"id":"item","kind":"text"},{"id":"w","kind":"length"},{"id":"h","kind":"length"},{"id":"q","kind":"count"},{"id":"a","kind":"area"},{"id":"fx-perim","kind":"length","formula":"Perimeter","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-wall-area","kind":"area","formula":"Wall area","type":{"k":"num","p":2,"count":false,"lit":false}},{"id":"fx-tall","kind":"text","formula":"Tall","type":{"k":"text"}},{"id":"fx-many","kind":"text","formula":"Many","type":{"k":"bool"}},{"id":"fx-width-m","kind":"length","formula":"Width (m)","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-check","kind":"length","formula":"Check","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-pick","kind":"length","formula":"Pick","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-loop","kind":"text","formula":"Loop","bad":"error"},{"id":"fx-units","kind":"text","formula":"Units","bad":"units"},{"id":"fx-power","kind":"text","formula":"Power","bad":"units"},{"id":"fx-zero","kind":"length","formula":"Zero","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-words","kind":"text","formula":"Words","bad":"error"}],"rows":[["Door","900","2100","2","1.89","6000.0 mm","1890000 mm²","yes","Y","0.9 mm","300.0 mm","901.0 mm","bad","unit clash","unit clash","div 0","bad"],["Window","1200","1500","4","1.8","5400.0 mm","1800000 mm²","yes","Y","1.2 mm","400.0 mm","1201.0 mm","bad","unit clash","unit clash","div 0","bad"],["Post","100","3000","1","0.3","6200.0 mm","300000 mm²","no","N","0.1 mm","33.3 mm","101.0 mm","bad","unit clash","unit clash","div 0","bad"]],"vals":[[null,900,2100,2,1.89,6000,1890000,null,1,0.9,300,901,null,null,null,null,null],[null,1200,1500,4,1.8,5400,1800000,null,1,1.2,400,1201,null,null,null,null,null],[null,100,3000,1,0.3,6200,300000,null,0,0.1,33.3,101,null,null,null,null,null]],"ids":[["e1"],["e2"],["e3"]],"total":["Total","","","7","3.99","17600.0 mm","3990000 mm²","","","2.2 mm","733.3 mm","2203.0 mm","","","","",""],"totalVals":[null,null,null,7,3.99,17600,3990000,null,null,2.2,733.3,2203,null,null,null,null,null],"cellIds":null},"errors":[{"label":"Loop","error":{"code":"loop","name":"Loop"}},{"label":"Units","error":{"code":"units","verb":"add","a":"length","b":"count"}},{"label":"Power","error":{"code":"power"}},{"label":"Words","error":{"code":"words"}}]}"##
        ))
    );
    let f2 = want(
        r##"[{"label":"Perimeter","expr":"(w + h) * 2","unit":"mm"},{"label":"Chained","expr":"Perimeter / 2"},{"label":"UnitRef","expr":"Width"},{"label":"BareArea","expr":"Area"},{"label":"AbsNeg","expr":"abs(-w)"},{"label":"Round2","expr":"round(w * h, 1)","unit":"m"},{"label":"Qty2","expr":"q * 2"},{"label":"Text2","expr":"text(w, 1)"},{"label":"Concat","expr":"Item & \"-x\""},{"label":"Not","expr":"not(q)"},{"label":"Yes","expr":"q > 1 = Many"},{"label":"Late","expr":"Later + 1"},{"label":"Later","expr":"2"}]"##,
    );
    let got2 = with_formulas(&table, &f2, &fmt, Some(&words)).unwrap_or(Value::Null);
    assert_eq!(
        stringify(&got2),
        stringify(&want(
            r##"{"table":{"key":"t","title":"T","head":["Item","Width (mm)","Height (mm)","Qty","Area (m²)","Perimeter","Chained","UnitRef","BareArea","AbsNeg","Round2","Qty2","Text2","Concat","Not","Yes","Late"],"cols":[{"id":"item","kind":"text"},{"id":"w","kind":"length"},{"id":"h","kind":"length"},{"id":"q","kind":"count"},{"id":"a","kind":"area"},{"id":"fx-perimeter","kind":"length","formula":"Perimeter","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-chained","kind":"length","formula":"Chained","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-unitref","kind":"length","formula":"UnitRef","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-barearea","kind":"area","formula":"BareArea","type":{"k":"num","p":2,"count":false,"lit":false}},{"id":"fx-absneg","kind":"length","formula":"AbsNeg","type":{"k":"num","p":1,"count":false,"lit":false}},{"id":"fx-round2","kind":"area","formula":"Round2","type":{"k":"num","p":2,"count":false,"lit":false}},{"id":"fx-qty2","kind":"number","formula":"Qty2","type":{"k":"num","p":0,"count":false,"lit":false}},{"id":"fx-text2","kind":"text","formula":"Text2","bad":"error"},{"id":"fx-concat","kind":"text","formula":"Concat","bad":"error"},{"id":"fx-not","kind":"text","formula":"Not","bad":"error"},{"id":"fx-yes","kind":"text","formula":"Yes","bad":"error"},{"id":"fx-late","kind":"text","formula":"Late","bad":"error"}],"rows":[["Door","900","2100","2","1.89","6000.0 mm","3000.0 mm","900.0 mm","2 mm²","900.0 mm","1900000 mm²","4","bad","bad","bad","bad","bad"],["Window","1200","1500","4","1.8","5400.0 mm","2700.0 mm","1200.0 mm","2 mm²","1200.0 mm","1800000 mm²","8","bad","bad","bad","bad","bad"],["Post","100","3000","1","0.3","6200.0 mm","3100.0 mm","100.0 mm","0 mm²","100.0 mm","300000 mm²","2","bad","bad","bad","bad","bad"]],"vals":[[null,900,2100,2,1.89,6000,3000,900,1.89,900,1900000,4,null,null,null,null,null],[null,1200,1500,4,1.8,5400,2700,1200,1.8,1200,1800000,8,null,null,null,null,null],[null,100,3000,1,0.3,6200,3100,100,0.3,100,300000,2,null,null,null,null,null]],"ids":[["e1"],["e2"],["e3"]],"total":["Total","","","7","3.99","17600.0 mm","8800.0 mm","2200.0 mm","4 mm²","2200.0 mm","4000000 mm²","","","","","",""],"totalVals":[null,null,null,7,3.99,17600,8800,2200,3.9899999999999998,2200,4000000,null,null,null,null,null,null],"cellIds":null},"errors":[{"label":"Text2","error":{"code":"unsupported","name":"text"}},{"label":"Concat","error":{"code":"unsupported","name":"&"}},{"label":"Not","error":{"code":"unsupported","name":"not"}},{"label":"Yes","error":{"code":"syntax","at":7}},{"label":"Late","error":{"code":"unknown","name":"Later"}}]}"##
        ))
    );
    // cleanFormulas: ids, duplicate labels, loops, limits, the error objects
    let clean = clean_formulas(&want(
        r##"[{"label":"Perim","expr":"(w + h) * 2","unit":"mm","decimals":1},{"id":"p2","label":"Perim","expr":"w"},{"label":"Self","expr":"Self + 1"},{"label":"A","expr":"B + 1"},{"label":"B","expr":"A + 1"},{"label":"","expr":"w"},{"label":"Bad","expr":"sqrt(w)"},{"label":"Long","expr":"w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w + w"},{"label":"Empty","expr":"   "},{"label":"NoFn","expr":"w +"},{"label":"Dec","expr":"w / 1000","unit":"m","decimals":7},{"label":"UnitBad","expr":"w","unit":"km"},{"id":"weird id","label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"},{"label":"Weird","expr":"w"}]"##,
    ));
    assert_eq!(
        stringify(&clean),
        stringify(&want(
            r##"{"formulas":[{"id":"perim","label":"Perim","expr":"(w + h) * 2","unit":"mm","decimals":1},{"id":"self","label":"Self","expr":"Self + 1"},{"id":"bad","label":"Bad","expr":"sqrt(w)"},{"id":"dec","label":"Dec","expr":"w / 1000","unit":"m"},{"id":"unitbad","label":"UnitBad","expr":"w"},{"id":"weird","label":"Weird","expr":"w"}],"errors":[{"label":"Perim","code":"twice"},{"label":"","code":"nolabel"},{"label":"Long","code":"long"},{"label":"Empty","code":"empty"},{"label":"NoFn","code":"syntax","at":4},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"Weird","code":"twice"},{"label":"A","code":"loop","name":"A"},{"label":"B","code":"loop","name":"B"}]}"##
        ))
    );
    // checkFormula
    let checks: Vec<(&str, Value)> = vec![
        ("Perimeter", want(r##"{"expr":"(w + h) * 2","unit":"mm"}"##)),
        ("area", want(r##"{"expr":"w * h"}"##)),
        ("bool", want(r##"{"expr":"q > 1"}"##)),
        ("text", want(r##"{"expr":"if(q > 1, \"yes\", \"no\")"}"##)),
        ("units", want(r##"{"expr":"w + q"}"##)),
        ("power", want(r##"{"expr":"w * w * w * w"}"##)),
        ("empty", want(r##"{"expr":"  "}"##)),
        ("unknown", want(r##"{"expr":"nope"}"##)),
    ];
    let check_want = want(
        r##"{"Perimeter":{"kind":"length"},"area":{"kind":"area"},"bool":{"kind":"text"},"text":{"kind":"text"},"units":{"error":{"code":"units","verb":"add","a":"length","b":"count"}},"power":{"error":{"code":"power"}},"empty":{"error":{"code":"empty"}},"unknown":{"error":{"code":"unknown","name":"nope"}}}"##,
    );
    for (label, fml) in checks {
        assert_eq!(stringify(&check_formula(&table, &fml)), stringify(&check_want[label]), "{label}");
    }
    assert_eq!(names_of(&table), ["item", "w", "h", "q", "a"]);
    // describeError
    let errs: Vec<Value> = vec![
        want(r##"{"code":"units","verb":"add","a":"length","b":"count"}"##),
        want(r##"{"code":"units","verb":"subtract","a":"area","b":"length"}"##),
        want(r##"{"code":"units","verb":"compare","a":"length","b":"count"}"##),
        want(r##"{"code":"units","verb":"pick","a":"length","b":"area"}"##),
        want(r##"{"code":"units","verb":"choose","a":"length","b":"volume"}"##),
        want(r##"{"code":"unknown","name":"x"}"##),
        want(r##"{"code":"syntax","at":3}"##),
        want(r##"{"code":"loop","name":"A"}"##),
        want(r##"{"code":"ifmix","a":"length","b":"words"}"##),
        want(r##"{"code":"nolabel"}"##),
        want(r##"{"code":"many"}"##),
        want(r##"{"code":"twice"}"##),
        want(r##"{"code":"unsupported","name":"sqrt"}"##),
        want(r##"{"code":"args","name":"round"}"##),
        want(r##"{"code":"badref","name":"x"}"##),
        want(r##"{"code":"power"}"##),
        want(r##"{"code":"words"}"##),
        want(r##"{"code":"empty"}"##),
        want(r##"{"code":"long"}"##),
        want(r##"{"code":"exponent"}"##),
        want(r##"{"code":"iftest"}"##),
        want(r##"{"code":"value"}"##),
        want(r##"{"code":"zero"}"##),
        want(r##"{"code":"error"}"##),
        want(r##"{"code":"number"}"##),
        want(r##"{"code":"count"}"##),
        want(r##"{"code":"length"}"##),
        want(r##"{"code":"area"}"##),
        want(r##"{"code":"volume"}"##),
        want(r##"{"code":"answer"}"##),
        want(r##"{"code":"power"}"##),
    ];
    let want_words = want(
        r##"["adds a length to a count","subtracts a length from an area","compares a length with a count","picks between a length and an area","gives a length one way and a volume the other","there is nothing called “x” here","it cannot be read at character 3","“A” would make a loop: a formula uses columns and the formulas above it","if() gives a length one way and words the other","a formula column needs a name","at most 12 formula columns","two formula columns have the same name","that function or sign cannot be used here","round() has the wrong number or kind of values","“x” has an error of its own","the result is not a number, length, area or volume","it does arithmetic with words","there is no formula","the formula is too long","a length can only be raised to a whole number written in the formula","the test of if() has to be a yes or no","value","zero","error","number","count","length","area","volume","answer","the result is not a number, length, area or volume"]"##,
    );
    for (i, e) in errs.iter().enumerate() {
        assert_eq!(describe_error(e), want_words[i].as_str().unwrap_or(""), "error {i}");
    }
}
