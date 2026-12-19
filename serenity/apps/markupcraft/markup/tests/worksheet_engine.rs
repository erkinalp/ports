//! The worksheet engine (`worksheet.js`) against the JS module run under node: cleanWorksheet, runWorksheet (a
//! grouped, filtered, sorted sheet with sums/averages/counts/max, a formula error cell, totals), toCsv,
//! toXlsxSheet, fieldsOf, tableLayout and the edge cases.

use cc_markup::json::stringify;
use cc_markup::worksheet::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_worksheet_engine() {
    let raw = json!({ "id": "w12", "name": "Walls by level", "source": "walls", "columns": [
        { "label": "Name", "expr": "name" }, { "label": "Level", "expr": "level" },
        { "label": "Qty", "expr": "qty", "total": "sum", "dec": 2 }, { "label": "Area", "expr": "area", "total": "avg", "dec": 1 },
        { "label": "Bad", "expr": "qty +", "total": "count" }, { "expr": "[Net area]", "total": "max" }
    ], "group": "level", "filter": "qty > 1", "sort": { "col": 0, "dir": 1 }, "onSheet": true });
    let rows = json!([
        { "name": "B", "level": "L2", "qty": 2.555, "area": 10.04, "Net area": 5 },
        { "name": "A", "level": "L1", "qty": 3, "area": 4.16, "Net area": 7 },
        { "name": "C", "level": "L1", "qty": 0.5, "area": 1, "Net area": 1 },
        { "name": "D", "level": "L2", "qty": 4, "area": 2, "Net area": 2 },
    ]);
    let sources = vec!["walls".to_string()];
    let ws = clean_worksheet(&raw, Some(&sources)).unwrap_or(Value::Null);
    assert_eq!(
        stringify(&ws),
        stringify(&want(
            r##"{"id":"w12","name":"Walls by level","source":"walls","columns":[{"label":"Name","expr":"name","total":"","dec":null},{"label":"Level","expr":"level","total":"","dec":null},{"label":"Qty","expr":"qty","total":"sum","dec":2},{"label":"Area","expr":"area","total":"avg","dec":1},{"label":"Bad","expr":"qty +","total":"count","dec":null},{"label":"[Net area]","expr":"[Net area]","total":"max","dec":null}],"group":"level","filter":"qty > 1","sort":{"col":0,"dir":1},"onSheet":true}"##
        ))
    );
    let res = run_worksheet(&ws, &rows);
    assert_eq!(
        stringify(&res),
        stringify(&want(
            r##"{"head":["Name","Level","Qty","Area","Bad","[Net area]"],"body":[{"kind":"group","cells":["L1","","","","",""]},{"kind":"row","cells":["A","L1",3,4.2,"#ERR",7]},{"kind":"subtotal","cells":["","",3,4.2,1,7]},{"kind":"group","cells":["L2","","","","",""]},{"kind":"row","cells":["B","L2",2.56,10,"#ERR",5]},{"kind":"row","cells":["D","L2",4,2,"#ERR",2]},{"kind":"subtotal","cells":["","",6.56,6,2,5]}],"totals":["","",9.56,5.4,3,7],"errors":[{"col":4,"msg":"missing at 5"}],"count":3}"##
        ))
    );
    assert_eq!(
        to_csv(&res, "Total"),
        "Name,Level,Qty,Area,Bad,[Net area]\r\nL1,,,,,\r\nA,L1,3,4.2,#ERR,7\r\n,,3,4.2,1,7\r\nL2,,,,,\r\nB,L2,2.56,10,#ERR,5\r\nD,L2,4,2,#ERR,2\r\n,,6.56,6,2,5\r\nTotal,,9.56,5.4,3,7\r\n"
    );
    assert_eq!(
        to_csv(&res, "Total general"),
        "Name,Level,Qty,Area,Bad,[Net area]\r\nL1,,,,,\r\nA,L1,3,4.2,#ERR,7\r\n,,3,4.2,1,7\r\nL2,,,,,\r\nB,L2,2.56,10,#ERR,5\r\nD,L2,4,2,#ERR,2\r\n,,6.56,6,2,5\r\nTotal general,,9.56,5.4,3,7\r\n"
    );
    assert_eq!(
        stringify(&to_xlsx_sheet(&res, "Walls/Sheet:1?", "Total")),
        stringify(&want(
            r##"{"name":"Walls Sheet 1 ","cols":[8,8,8,8,8,12],"rows":[[{"v":"Name","s":"head"},{"v":"Level","s":"head"},{"v":"Qty","s":"head"},{"v":"Area","s":"head"},{"v":"Bad","s":"head"},{"v":"[Net area]","s":"head"}],[{"v":"L1","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"}],["A","L1",3,4.2,"#ERR",7],[{"v":"","s":"head"},{"v":"","s":"head"},{"v":3,"s":"head"},{"v":4.2,"s":"head"},{"v":1,"s":"head"},{"v":7,"s":"head"}],[{"v":"L2","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"},{"v":"","s":"head"}],["B","L2",2.56,10,"#ERR",5],["D","L2",4,2,"#ERR",2],[{"v":"","s":"head"},{"v":"","s":"head"},{"v":6.56,"s":"head"},{"v":6,"s":"head"},{"v":2,"s":"head"},{"v":5,"s":"head"}],[{"v":"Total","s":"head"},{"v":"","s":"head"},{"v":9.56,"s":"head"},{"v":5.4,"s":"head"},{"v":3,"s":"head"},{"v":7,"s":"head"}]],"freeze":1}"##
        ))
    );
    assert_eq!(fields_of(&rows), ["name", "level", "qty", "area", "Net area"]);
    let lo = Layout { x0: 10.0, y1: 200.0, width: 180.0, row_h: 5.0, text_h: 1.8, max_rows: 1000, total_label: "Total" };
    assert_eq!(
        stringify(&table_layout(&res, lo)),
        stringify(&want(
            r##"{"strokes":[{"pts":[{"x":10,"y":195},{"x":190,"y":195}],"w":0.35},{"pts":[{"x":10,"y":190},{"x":190,"y":190}],"w":0.13},{"pts":[{"x":10,"y":185},{"x":190,"y":185}],"w":0.13},{"pts":[{"x":10,"y":180},{"x":190,"y":180}],"w":0.13},{"pts":[{"x":10,"y":175},{"x":190,"y":175}],"w":0.13},{"pts":[{"x":10,"y":170},{"x":190,"y":170}],"w":0.13},{"pts":[{"x":10,"y":165},{"x":190,"y":165}],"w":0.13},{"pts":[{"x":10,"y":160},{"x":190,"y":160}],"w":0.13},{"pts":[{"x":10,"y":155},{"x":190,"y":155}],"w":0.35},{"pts":[{"x":10,"y":200},{"x":190,"y":200}],"w":0.35},{"pts":[{"x":10,"y":200},{"x":10,"y":155}],"w":0.35},{"pts":[{"x":38.125,"y":200},{"x":38.125,"y":155}],"w":0.13},{"pts":[{"x":66.25,"y":200},{"x":66.25,"y":155}],"w":0.13},{"pts":[{"x":88.75,"y":200},{"x":88.75,"y":155}],"w":0.13},{"pts":[{"x":111.25,"y":200},{"x":111.25,"y":155}],"w":0.13},{"pts":[{"x":133.75,"y":200},{"x":133.75,"y":155}],"w":0.13},{"pts":[{"x":190,"y":200},{"x":190,"y":155}],"w":0.35}],"texts":[{"x":11,"y":196.79999999999998,"h":1.8,"text":"Name","align":"left","bold":true},{"x":39.125,"y":196.79999999999998,"h":1.8,"text":"Level","align":"left","bold":true},{"x":67.25,"y":196.79999999999998,"h":1.8,"text":"Qty","align":"left","bold":true},{"x":89.75,"y":196.79999999999998,"h":1.8,"text":"Area","align":"left","bold":true},{"x":112.25,"y":196.79999999999998,"h":1.8,"text":"Bad","align":"left","bold":true},{"x":134.75,"y":196.79999999999998,"h":1.8,"text":"[Net area]","align":"left","bold":true},{"x":11,"y":191.79999999999998,"h":1.8,"text":"L1","align":"left","bold":true},{"x":39.125,"y":191.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":67.25,"y":191.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":89.75,"y":191.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":112.25,"y":191.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":134.75,"y":191.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":11,"y":186.79999999999998,"h":1.8,"text":"A","align":"left","bold":false},{"x":39.125,"y":186.79999999999998,"h":1.8,"text":"L1","align":"left","bold":false},{"x":87.75,"y":186.79999999999998,"h":1.8,"text":"3","align":"right","bold":false},{"x":110.25,"y":186.79999999999998,"h":1.8,"text":"4.2","align":"right","bold":false},{"x":112.25,"y":186.79999999999998,"h":1.8,"text":"#ERR","align":"left","bold":false},{"x":189,"y":186.79999999999998,"h":1.8,"text":"7","align":"right","bold":false},{"x":11,"y":181.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":39.125,"y":181.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":87.75,"y":181.79999999999998,"h":1.8,"text":"3","align":"right","bold":true},{"x":110.25,"y":181.79999999999998,"h":1.8,"text":"4.2","align":"right","bold":true},{"x":132.75,"y":181.79999999999998,"h":1.8,"text":"1","align":"right","bold":true},{"x":189,"y":181.79999999999998,"h":1.8,"text":"7","align":"right","bold":true},{"x":11,"y":176.79999999999998,"h":1.8,"text":"L2","align":"left","bold":true},{"x":39.125,"y":176.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":67.25,"y":176.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":89.75,"y":176.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":112.25,"y":176.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":134.75,"y":176.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":11,"y":171.79999999999998,"h":1.8,"text":"B","align":"left","bold":false},{"x":39.125,"y":171.79999999999998,"h":1.8,"text":"L2","align":"left","bold":false},{"x":87.75,"y":171.79999999999998,"h":1.8,"text":"2.56","align":"right","bold":false},{"x":110.25,"y":171.79999999999998,"h":1.8,"text":"10","align":"right","bold":false},{"x":112.25,"y":171.79999999999998,"h":1.8,"text":"#ERR","align":"left","bold":false},{"x":189,"y":171.79999999999998,"h":1.8,"text":"5","align":"right","bold":false},{"x":11,"y":166.79999999999998,"h":1.8,"text":"D","align":"left","bold":false},{"x":39.125,"y":166.79999999999998,"h":1.8,"text":"L2","align":"left","bold":false},{"x":87.75,"y":166.79999999999998,"h":1.8,"text":"4","align":"right","bold":false},{"x":110.25,"y":166.79999999999998,"h":1.8,"text":"2","align":"right","bold":false},{"x":112.25,"y":166.79999999999998,"h":1.8,"text":"#ERR","align":"left","bold":false},{"x":189,"y":166.79999999999998,"h":1.8,"text":"2","align":"right","bold":false},{"x":11,"y":161.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":39.125,"y":161.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":87.75,"y":161.79999999999998,"h":1.8,"text":"6.56","align":"right","bold":true},{"x":110.25,"y":161.79999999999998,"h":1.8,"text":"6","align":"right","bold":true},{"x":132.75,"y":161.79999999999998,"h":1.8,"text":"2","align":"right","bold":true},{"x":189,"y":161.79999999999998,"h":1.8,"text":"5","align":"right","bold":true},{"x":11,"y":156.79999999999998,"h":1.8,"text":"Total","align":"left","bold":true},{"x":39.125,"y":156.79999999999998,"h":1.8,"text":"","align":"left","bold":true},{"x":87.75,"y":156.79999999999998,"h":1.8,"text":"9.56","align":"right","bold":true},{"x":110.25,"y":156.79999999999998,"h":1.8,"text":"5.4","align":"right","bold":true},{"x":132.75,"y":156.79999999999998,"h":1.8,"text":"3","align":"right","bold":true},{"x":189,"y":156.79999999999998,"h":1.8,"text":"7","align":"right","bold":true}],"height":45,"rows":9}"##
        ))
    );
    // a second sheet: no grouping, sort descending, a boolean and a text column, no totals text
    let raw2 = json!({ "id": "w1", "source": "s", "columns": [{ "label": "N", "expr": "n", "total": "sum", "dec": 0 }, { "expr": "n * 2", "total": "min" }, { "label": "T", "expr": "t" }, { "expr": "b" }], "sort": { "col": 1, "dir": -1 } });
    let rows2 = json!([{ "n": 1, "t": "a", "b": true }, { "n": 2.4, "t": "", "b": false }, { "n": -0.5, "t": "x", "b": null }]);
    let ws2 = clean_worksheet(&raw2, Some(&["s".to_string(), "x".to_string()])).unwrap_or(Value::Null);
    assert_eq!(
        stringify(&ws2),
        stringify(&want(
            r##"{"id":"w1","name":"w1","source":"s","columns":[{"label":"N","expr":"n","total":"sum","dec":0},{"label":"n * 2","expr":"n * 2","total":"min","dec":null},{"label":"T","expr":"t","total":"","dec":null},{"label":"b","expr":"b","total":"","dec":null}],"group":"","filter":"","sort":{"col":1,"dir":-1},"onSheet":false}"##
        ))
    );
    let res2 = run_worksheet(&ws2, &rows2);
    assert_eq!(
        stringify(&res2),
        stringify(&want(
            r##"{"head":["N","n * 2","T","b"],"body":[{"kind":"row","cells":[2,4.8,"",false]},{"kind":"row","cells":[1,2,"a",true]},{"kind":"row","cells":[-1,-1,"x",null]}],"totals":[2,-1,"",""],"errors":[],"count":3}"##
        ))
    );
    assert_eq!(to_csv(&res2, "Total"), "N,n * 2,T,b\r\n2,4.8,,false\r\n1,2,a,true\r\n-1,-1,x,\r\n2,-1,,\r\n");
    assert_eq!(
        stringify(&to_xlsx_sheet(&res2, "Worksheet", "Total")),
        stringify(&want(
            r##"{"name":"Worksheet","cols":[8,8,8,8],"rows":[[{"v":"N","s":"head"},{"v":"n * 2","s":"head"},{"v":"T","s":"head"},{"v":"b","s":"head"}],[2,4.8,"",false],[1,2,"a",true],[-1,-1,"x",null],[{"v":2,"s":"head"},{"v":-1,"s":"head"},{"v":"","s":"head"},{"v":"","s":"head"}]],"freeze":1}"##
        ))
    );
    assert_eq!(fields_of(&rows2), ["n", "t", "b"]);
    assert_eq!(
        stringify(&table_layout(&res2, Layout::default())),
        stringify(&want(
            r##"{"strokes":[{"pts":[{"x":0,"y":-5},{"x":180,"y":-5}],"w":0.35},{"pts":[{"x":0,"y":-10},{"x":180,"y":-10}],"w":0.13},{"pts":[{"x":0,"y":-15},{"x":180,"y":-15}],"w":0.13},{"pts":[{"x":0,"y":-20},{"x":180,"y":-20}],"w":0.13},{"pts":[{"x":0,"y":-25},{"x":180,"y":-25}],"w":0.35},{"pts":[{"x":0,"y":0},{"x":180,"y":0}],"w":0.35},{"pts":[{"x":0,"y":0},{"x":0,"y":-25}],"w":0.35},{"pts":[{"x":33.75,"y":0},{"x":33.75,"y":-25}],"w":0.13},{"pts":[{"x":90,"y":0},{"x":90,"y":-25}],"w":0.13},{"pts":[{"x":123.75,"y":0},{"x":123.75,"y":-25}],"w":0.13},{"pts":[{"x":180,"y":0},{"x":180,"y":-25}],"w":0.35}],"texts":[{"x":1,"y":-3.1999999999999997,"h":1.8,"text":"N","align":"left","bold":true},{"x":34.75,"y":-3.1999999999999997,"h":1.8,"text":"n * 2","align":"left","bold":true},{"x":91,"y":-3.1999999999999997,"h":1.8,"text":"T","align":"left","bold":true},{"x":124.75,"y":-3.1999999999999997,"h":1.8,"text":"b","align":"left","bold":true},{"x":32.75,"y":-8.200000000000001,"h":1.8,"text":"2","align":"right","bold":false},{"x":89,"y":-8.200000000000001,"h":1.8,"text":"4.8","align":"right","bold":false},{"x":91,"y":-8.200000000000001,"h":1.8,"text":"","align":"left","bold":false},{"x":124.75,"y":-8.200000000000001,"h":1.8,"text":"false","align":"left","bold":false},{"x":32.75,"y":-13.200000000000001,"h":1.8,"text":"1","align":"right","bold":false},{"x":89,"y":-13.200000000000001,"h":1.8,"text":"2","align":"right","bold":false},{"x":91,"y":-13.200000000000001,"h":1.8,"text":"a","align":"left","bold":false},{"x":124.75,"y":-13.200000000000001,"h":1.8,"text":"true","align":"left","bold":false},{"x":32.75,"y":-18.2,"h":1.8,"text":"-1","align":"right","bold":false},{"x":89,"y":-18.2,"h":1.8,"text":"-1","align":"right","bold":false},{"x":91,"y":-18.2,"h":1.8,"text":"x","align":"left","bold":false},{"x":124.75,"y":-18.2,"h":1.8,"text":"","align":"left","bold":false},{"x":32.75,"y":-23.2,"h":1.8,"text":"2","align":"right","bold":true},{"x":89,"y":-23.2,"h":1.8,"text":"-1","align":"right","bold":true},{"x":91,"y":-23.2,"h":1.8,"text":"","align":"left","bold":true},{"x":124.75,"y":-23.2,"h":1.8,"text":"","align":"left","bold":true}],"height":25,"rows":5}"##
        ))
    );
    // the edges: bad ids, unknown sources, empty columns, odd column values, sort out of range, bad group/filter
    assert!(clean_worksheet(&Value::Null, None).is_none());
    assert!(clean_worksheet(&json!({}), None).is_none());
    assert!(clean_worksheet(&json!({ "id": "x1", "source": "s", "columns": [] }), None).is_none());
    assert!(clean_worksheet(&json!({ "id": "w1", "source": "s", "columns": [{ "expr": "n" }] }), Some(&["other".to_string()])).is_none());
    assert_eq!(
        stringify(&clean_worksheet(&json!({ "id": "w1", "source": "s", "columns": [{}] }), None).unwrap_or(Value::Null)),
        stringify(&want(
            r##"{"id":"w1","name":"w1","source":"s","columns":[{"label":"","expr":"","total":"","dec":null}],"group":"","filter":"","sort":null,"onSheet":false}"##
        ))
    );
    assert_eq!(stringify(&clean_worksheet(&json!({ "id": "w1", "source": "s", "columns": [{ "expr": "n", "dec": 9 }], "sort": { "col": 5, "dir": -1 }, "group": "n +", "filter": "(n" }), None).unwrap_or(Value::Null)), stringify(&want(r##"{"id":"w1","name":"w1","source":"s","columns":[{"label":"n","expr":"n","total":"","dec":null}],"group":"","filter":"","sort":null,"onSheet":false}"##)));
    assert_eq!(
        stringify(
            &clean_worksheet(
                &json!({ "id": "w1", "source": "s", "columns": [{ "label": "a", "expr": "n", "total": "bogus", "dec": -1 }, 5] }),
                None
            )
            .unwrap_or(Value::Null)
        ),
        stringify(&want(
            r##"{"id":"w1","name":"w1","source":"s","columns":[{"label":"a","expr":"n","total":"","dec":null}],"group":"","filter":"","sort":null,"onSheet":false}"##
        ))
    );
    assert!(fields_of(&Value::Null).is_empty());
    assert_eq!(fields_of(&json!([null, 5, { "a": 1 }, { "a": 2, "b": 3 }])), ["a", "b"]);
    let ews = clean_worksheet(&json!({ "id": "w1", "source": "s", "columns": [{ "expr": "n" }] }), None).unwrap_or(Value::Null);
    assert_eq!(
        stringify(&run_worksheet(&ews, &json!([]))),
        stringify(&want(r##"{"head":["n"],"body":[],"totals":null,"errors":[],"count":0}"##))
    );
}
