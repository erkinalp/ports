//! The one table layout engine (`tables/table.js`) against the JS module run under node: the clean layout/standard,
//! with_standard, apply_layout (groups, subtotals, the grand total, title vars), figure ids, matrix/TSV, the sheet and
//! the elements sheet.

use cc_markup::js::num_to_string;
use cc_markup::json::stringify;
use cc_markup::tables::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn table() -> Value {
    serde_json::from_str(r##"{ "key": "qto", "title": "Doors", "head": ["Level","Type","Width","Count"], "cols": [{ "id": "lvl", "kind": "text", "role": "level" }, { "id": "type", "kind": "text", "role": "type" }, { "id": "w", "kind": "length", "sum": false }, { "id": "n", "kind": "count" }], "rows": [["L1","D1","900",2],["L1","D2","800",1],["L2","D1","900",3],["L10","D1","1000",1]], "vals": [[null,null,900,2],[null,null,800,1],[null,null,900,3],[null,null,1000,1]], "ids": [["a","b"],["c"],["d"],["e"]], "cellIds": [[null,null,["a","b"],[null]], null, null, null], "total": ["","Total","900 mm","7"], "totalVals": [null,null,3600,7], "note": "note" }"##).unwrap_or(Value::Null)
}
fn layout() -> Value {
    json!({ "columns": ["lvl", "type", "w", "n"], "groupBy": "lvl", "totals": "groups", "title": "{schedule} — {project}", "headings": { "case": "upper" } })
}
fn standard() -> Value {
    json!({ "group": "level", "totals": "grand", "title": "{schedule} list", "headings": "title" })
}
fn fmt(kind: &str, n: f64) -> Option<String> {
    match kind {
        "count" | "number" => Some(num_to_string(n)),
        "length" => Some(format!("{:.2} m", n / 1000.0)),
        _ => None,
    }
}
fn native(kind: &str, n: f64) -> Option<f64> {
    match kind {
        "length" => Some(n / 1000.0),
        "count" => Some(n),
        _ => None,
    }
}

#[test]
fn the_layout_engine() {
    let t = table();
    assert_eq!(
        stringify(&clean_layout(&layout())),
        stringify(&want(
            r##"{"columns":["lvl","type","w","n"],"groupBy":"lvl","totals":"groups","title":"{schedule} — {project}","headings":{"case":"upper"}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_standard(&standard())),
        stringify(&want(r##"{"group":"level","totals":"grand","title":"{schedule} list","headings":"title"}"##))
    );
    assert_eq!(
        stringify(&with_standard(&layout(), &standard(), &t)),
        stringify(&want(
            r##"{"layout":{"columns":["lvl","type","w","n"],"groupBy":"lvl","totals":"groups","title":"{schedule} — {project}","headings":{"case":"upper"}},"from":{}}"##
        ))
    );
    let words = json!({ "total": "TOTAL", "subtotal": "Sub", "none": "(none)" });
    let vars = json!({ "project": "P1", "schedule": "Doors A" });
    let laid = apply_layout(&t, &layout(), &fmt, Some(&words), Some(&vars));
    assert_eq!(
        stringify(&laid),
        stringify(&want(
            r##"{"key":"qto","title":"Doors A — P1","head":["TYPE","WIDTH","COUNT"],"colIds":["type","w","n"],"kinds":["text","length","count"],"groupBy":"lvl","lines":[{"kind":"group","label":"LEVEL: L1","cells":["LEVEL: L1"],"vals":[null],"ids":["a","b","c"],"count":2},{"kind":"row","row":0,"cells":["D1","900",2],"vals":[null,900,2],"ids":["a","b"],"cellIds":[null,["a","b"],[null]]},{"kind":"row","row":1,"cells":["D2","800",1],"vals":[null,800,1],"ids":["c"]},{"kind":"subtotal","cells":["Sub (2)","","3"],"vals":[null,null,3],"ids":["a","b","c"],"count":2},{"kind":"group","label":"LEVEL: L2","cells":["LEVEL: L2"],"vals":[null],"ids":["d"],"count":1},{"kind":"row","row":2,"cells":["D1","900",3],"vals":[null,900,3],"ids":["d"]},{"kind":"subtotal","cells":["Sub (1)","","3"],"vals":[null,null,3],"ids":["d"],"count":1},{"kind":"group","label":"LEVEL: L10","cells":["LEVEL: L10"],"vals":[null],"ids":["e"],"count":1},{"kind":"row","row":3,"cells":["D1","1000",1],"vals":[null,1000,1],"ids":["e"]},{"kind":"subtotal","cells":["Sub (1)","","1"],"vals":[null,null,1],"ids":["e"],"count":1},{"kind":"total","cells":["TOTAL (4)","","7"],"vals":[null,null,7],"ids":["a","b","c","d","e"],"count":4}],"note":"note","count":4}"##
        ))
    );
    assert_eq!(stringify(&Value::Array(figure_ids(&laid, 1, Some(2)))), stringify(&want(r##"[null]"##)));
    assert_eq!(stringify(&Value::Array(figure_ids(&laid, 1, Some(0)))), stringify(&want(r##"["a","b"]"##)));
    assert!(figure_ids(&laid, 99, Some(0)).is_empty());
    assert_eq!(
        stringify(&Value::Array(to_matrix(&laid).into_iter().map(|r| Value::Array(r)).collect::<Vec<_>>().clone())),
        stringify(&want(
            r##"[["TYPE","WIDTH","COUNT"],["LEVEL: L1","",""],["D1","900",2],["D2","800",1],["Sub (2)","","3"],["LEVEL: L2","",""],["D1","900",3],["Sub (1)","","3"],["LEVEL: L10","",""],["D1","1000",1],["Sub (1)","","1"],["TOTAL (4)","","7"]]"##
        ))
    );
    assert_eq!(to_tsv(&laid), want(r##""TYPE\tWIDTH\tCOUNT\nLEVEL: L1\t\t\nD1\t900\t2\nD2\t800\t1\nSub (2)\t\t3\nLEVEL: L2\t\t\nD1\t900\t3\nSub (1)\t\t3\nLEVEL: L10\t\t\nD1\t1000\t1\nSub (1)\t\t1\nTOTAL (4)\t\t7\n""##).as_str().unwrap_or("").to_string());
    assert_eq!(
        stringify(&to_sheet(&laid, &native, None)),
        stringify(&want(
            r##"{"name":"Doors A — P1","rows":[[{"v":"TYPE","s":"head"},{"v":"WIDTH","s":"head"},{"v":"COUNT","s":"head"}],[{"v":"LEVEL: L1","s":"bold"}],["D1",{"v":0.9,"s":"qty"},{"v":2,"s":"int"}],["D2",{"v":0.8,"s":"qty"},{"v":1,"s":"int"}],[{"v":"Sub (2)","s":"bold"},null,{"v":3,"s":"bold"}],[{"v":"LEVEL: L2","s":"bold"}],["D1",{"v":0.9,"s":"qty"},{"v":3,"s":"int"}],[{"v":"Sub (1)","s":"bold"},null,{"v":3,"s":"bold"}],[{"v":"LEVEL: L10","s":"bold"}],["D1",{"v":1,"s":"qty"},{"v":1,"s":"int"}],[{"v":"Sub (1)","s":"bold"},null,{"v":1,"s":"bold"}],[{"v":"TOTAL (4)","s":"bold"},null,{"v":7,"s":"bold"}],[],["note"]],"cols":[11,10,10],"freeze":1}"##
        ))
    );
    let named = elements_sheet(&laid, "Elements", &|id: &Value| format!("G-{}", id.as_str().unwrap_or("")), None);
    assert_eq!(
        stringify(&named),
        stringify(&want(
            r##"{"name":"Elements","rows":[[{"v":"Line","s":"head"},{"v":"First cell","s":"head"},{"v":"Elements","s":"head"}],[2,"LEVEL: L1","G-a G-b G-c"],[3,"D1","G-a G-b"],[4,"D2","G-c"],[5,"Sub (2)","G-a G-b G-c"],[6,"LEVEL: L2","G-d"],[7,"D1","G-d"],[8,"Sub (1)","G-d"],[9,"LEVEL: L10","G-e"],[10,"D1","G-e"],[11,"Sub (1)","G-e"],[12,"TOTAL (4)","G-a G-b G-c G-d G-e"]],"cols":[8,30,80],"freeze":1}"##
        ))
    );
    let plain = apply_layout(&t, &json!({}), &|_, _| None, Some(&json!({})), Some(&json!({})));
    assert_eq!(
        stringify(&plain),
        stringify(&want(
            r##"{"key":"qto","title":"Doors","head":["Level","Type","Width","Count"],"colIds":["lvl","type","w","n"],"kinds":["text","text","length","count"],"groupBy":null,"lines":[{"kind":"row","row":0,"cells":["L1","D1","900",2],"vals":[null,null,900,2],"ids":["a","b"],"cellIds":[null,null,["a","b"],[null]]},{"kind":"row","row":1,"cells":["L1","D2","800",1],"vals":[null,null,800,1],"ids":["c"]},{"kind":"row","row":2,"cells":["L2","D1","900",3],"vals":[null,null,900,3],"ids":["d"]},{"kind":"row","row":3,"cells":["L10","D1","1000",1],"vals":[null,null,1000,1],"ids":["e"]},{"kind":"total","cells":["","Total","900 mm","7"],"vals":[null,null,3600,7],"ids":["a","b","c","d","e"],"count":4}],"note":"note","count":4}"##
        ))
    );
    assert_eq!(heading_case("a b", "title"), "A B");
    assert_eq!(heading_case("a b", "upper"), "A B");
    assert_eq!(heading_case("a b", "asis"), "a b");
    assert_eq!(fill_title("{schedule} - {project} {nope}", vars.as_object().unwrap()), "Doors A - P1 {nope}");
    assert_eq!(clean_layout(&Value::Null), json!({}));
    assert_eq!(
        stringify(&clean_layout(
            &json!({ "columns": ["a", "a", "", "x".repeat(200)], "totals": "bogus", "groupBy": "", "headings": { "case": "x" } })
        )),
        stringify(&want(
            r##"{"columns":["a","xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"],"groupBy":null}"##
        ))
    );
}
