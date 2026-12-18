//! `estimate-layout.js` against the JS module run under node: the estimate and sheet tables, the office standard
//! (group by type, grand total, the title pattern, upper headings), the plan, layoutAnswer and the no-standard case.

use cc_takeoff::defaults::{DefaultsProvider, has_defaults, schedule_standard, set_defaults};
use cc_takeoff::estimate_layout::*;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};
use std::sync::Arc;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

struct Std;
impl DefaultsProvider for Std {
    fn get(&self, id: &str, _ctx: &Value) -> Option<Value> {
        match id {
            "all.schedule.group" => Some(json!("type")),
            "all.schedule.totals" => Some(json!("grand")),
            "all.schedule.title" => Some(json!("{schedule} list")),
            "all.schedule.headings" => Some(json!("upper")),
            _ => None,
        }
    }
    fn source(&self) -> String {
        "Default Policies".into()
    }
}

#[test]
fn the_office_layout() {
    let keys: Vec<(&str, String)> = vec![
        ("x.sub", "Subcontract".to_string()),
        ("lay.estimate", "Estimate".to_string()),
        ("x.head.item", "Item".to_string()),
        ("x.head.type", "Type".to_string()),
        ("x.head.mat", "Material".to_string()),
        ("x.head.lab", "Labor".to_string()),
        ("x.head.total", "Total".to_string()),
        ("lay.sheets", "Quantities by sheet".to_string()),
        ("x.head.sheet", "Sheet".to_string()),
        ("x.head.qty", "Quantity".to_string()),
        ("x.head.unit", "Unit".to_string()),
        ("x.head.marks", "Marks".to_string()),
        ("x.total", "Job total".to_string()),
        ("lay.subtotal", "Subtotal".to_string()),
        ("lay.novalue", "—".to_string()),
        ("type.linear", "Linear".to_string()),
        ("type.area", "Area".to_string()),
        ("type.count", "Count".to_string()),
        ("type.fixed", "Typed quantity".to_string()),
    ];
    for (k, word) in keys {
        assert_eq!(cc_takeoff::i18n::t(k), word, "{k}");
    }
    let state = json!({ "items": [{ "id": "i1", "type": "linear" }, { "id": "i2", "type": "area" }, { "id": "i3", "type": "count" }, { "id": "i4", "type": "fixed" }] });
    let est = json!({ "rows": [
        { "kind": "item", "itemId": "i1", "type": "linear", "name": "Wall", "matExt": 1000, "labExt": 2000, "total": 3000 },
        { "kind": "item", "itemId": "i2", "type": "area", "name": "Floor", "matExt": 500, "labExt": 0, "total": 500 },
        { "kind": "subcontract", "name": "Sub 1", "matExt": 0, "labExt": 0, "total": 7000 },
        { "kind": "item", "itemId": "i3", "type": "count", "name": "Bad", "error": "no rate" },
    ] });
    let rows = json!([{ "sheet": "s1", "name": "Wall", "qty": 12.5, "unit": "m", "marks": 3 }, { "sheet": "s2", "name": "Floor", "qty": 4, "unit": "m²", "marks": 2 }, { "sheet": "s1", "name": "Door", "qty": 2, "unit": "EA", "marks": 2 }]);
    assert_eq!(
        stringify(&estimate_table(&state, &est)),
        stringify(&want(
            r##"{"key":"estimate","title":"Estimate","head":["Item","Type","Material","Labor","Total"],"cols":[{"id":"item","kind":"text"},{"id":"type","kind":"text","role":"type","order":["Linear","Area","Count","Typed quantity","Subcontract"]},{"id":"mat","kind":"money"},{"id":"lab","kind":"money"},{"id":"total","kind":"money"}],"rows":[["Wall","Linear","$10.00","$20.00","$30.00"],["Floor","Area","$5.00","$0.00","$5.00"],["Sub 1","Subcontract","$0.00","$0.00","$70.00"],["Bad","Count","","",""]],"vals":[[null,null,1000,2000,3000],[null,null,500,0,500],[null,null,0,0,7000],[null,null,null,null,null]],"ids":[[0],[1],[2],[3]],"total":null,"note":""}"##
        ))
    );
    assert_eq!(
        stringify(&sheet_table(&rows, &|k| format!("Sheet {k}"))),
        stringify(&want(
            r##"{"key":"sheets","title":"Quantities by sheet","head":["Sheet","Item","Quantity","Unit","Marks"],"cols":[{"id":"sheet","kind":"text","role":"level","order":["Sheet s1","Sheet s2"]},{"id":"item","kind":"text"},{"id":"qty","kind":"number"},{"id":"unit","kind":"text"},{"id":"marks","kind":"count"}],"rows":[["Sheet s1","Wall","12.5","m","3"],["Sheet s2","Floor","4","m²","2"],["Sheet s1","Door","2","EA","2"]],"vals":[[null,null,12.5,null,3],[null,null,4,null,2],[null,null,2,null,2]],"ids":[[0],[1],[2]],"total":null,"note":""}"##
        ))
    );
    // no add-on: the app's own layout, no answer for the assistant
    set_defaults(None);
    let l0 = estimate_layout(&state, &est, None);
    assert_eq!(
        stringify(&l0.value),
        stringify(&want(
            r##"{"laid":{"key":"estimate","title":"Estimate","head":["Item","Type","Material","Labor","Total"],"colIds":["item","type","mat","lab","total"],"kinds":["text","text","money","money","money"],"groupBy":null,"lines":[{"kind":"row","row":0,"cells":["Wall","Linear","$10.00","$20.00","$30.00"],"vals":[null,null,1000,2000,3000],"ids":[0]},{"kind":"row","row":1,"cells":["Floor","Area","$5.00","$0.00","$5.00"],"vals":[null,null,500,0,500],"ids":[1]},{"kind":"row","row":2,"cells":["Sub 1","Subcontract","$0.00","$0.00","$70.00"],"vals":[null,null,0,0,7000],"ids":[2]},{"kind":"row","row":3,"cells":["Bad","Count","","",""],"vals":[null,null,null,null,null],"ids":[3]}],"note":"","count":4},"from":{},"active":false,"plan":[{"kind":"row","index":0},{"kind":"row","index":1},{"kind":"row","index":2},{"kind":"row","index":3}],"title":"","groupedBy":null}"##
        ))
    );
    assert_eq!(layout_answer(&l0, &json!({ "total": "Total" })), Value::Null);
    // the Default Policies add-on sets the office standard
    set_defaults(Some(Arc::new(Std)));
    assert_eq!(
        stringify(&schedule_standard()),
        stringify(&want(r##"{"group":"type","totals":"grand","title":"{schedule} list","headings":"upper"}"##))
    );
    let l1 = estimate_layout(&state, &est, None);
    assert_eq!(
        stringify(&l1.value),
        stringify(&want(
            r##"{"laid":{"key":"estimate","title":"Estimate list","head":["ITEM","MATERIAL","LABOR","TOTAL"],"colIds":["item","mat","lab","total"],"kinds":["text","money","money","money"],"groupBy":"type","lines":[{"kind":"group","label":"TYPE: Linear","cells":["TYPE: Linear"],"vals":[null],"ids":[0],"count":1},{"kind":"row","row":0,"cells":["Wall","$10.00","$20.00","$30.00"],"vals":[null,1000,2000,3000],"ids":[0]},{"kind":"group","label":"TYPE: Area","cells":["TYPE: Area"],"vals":[null],"ids":[1],"count":1},{"kind":"row","row":1,"cells":["Floor","$5.00","$0.00","$5.00"],"vals":[null,500,0,500],"ids":[1]},{"kind":"group","label":"TYPE: Count","cells":["TYPE: Count"],"vals":[null],"ids":[3],"count":1},{"kind":"row","row":3,"cells":["Bad","","",""],"vals":[null,null,null,null],"ids":[3]},{"kind":"group","label":"TYPE: Subcontract","cells":["TYPE: Subcontract"],"vals":[null],"ids":[2],"count":1},{"kind":"row","row":2,"cells":["Sub 1","$0.00","$0.00","$70.00"],"vals":[null,0,0,7000],"ids":[2]},{"kind":"total","cells":["Job total (4)","$15.00","$20.00","$105.00"],"vals":[null,1500,2000,10500],"ids":[0,1,3,2],"count":4}],"note":"","count":4},"from":{"groupBy":true,"totals":true,"title":true,"headings":true},"active":true,"plan":[{"kind":"group","label":"TYPE: Linear","count":1},{"kind":"row","index":0},{"kind":"group","label":"TYPE: Area","count":1},{"kind":"row","index":1},{"kind":"group","label":"TYPE: Count","count":1},{"kind":"row","index":3},{"kind":"group","label":"TYPE: Subcontract","count":1},{"kind":"row","index":2}],"title":"Estimate list","groupedBy":"type"}"##
        ))
    );
    assert_eq!(l1.case_of("a b"), "A B");
    assert_eq!(
        stringify(&layout_answer(&l1, &json!({ "total": "Total", "mat": "Material" }))),
        stringify(&want(
            r##"{"title":"Estimate list","groupedBy":"type","fromOfficeStandard":["grouping","totals","title","headings"],"lines":[{"kind":"group","label":"TYPE: Linear","rows":1},{"kind":"row","row":0},{"kind":"group","label":"TYPE: Area","rows":1},{"kind":"row","row":1},{"kind":"group","label":"TYPE: Count","rows":1},{"kind":"row","row":3},{"kind":"group","label":"TYPE: Subcontract","rows":1},{"kind":"row","row":2}],"note":"The office standard (Default Policies) lays the table out this way; rows are named by their index in this answer. The job total is unchanged."}"##
        ))
    );
    let l2 = sheet_layout(&rows, &|k| format!("Sheet {k}"), None);
    assert_eq!(
        stringify(&l2.value),
        stringify(&want(
            r##"{"laid":{"key":"sheets","title":"Quantities by sheet list","head":["SHEET","ITEM","QUANTITY","UNIT","MARKS"],"colIds":["sheet","item","qty","unit","marks"],"kinds":["text","text","number","text","count"],"groupBy":null,"lines":[{"kind":"row","row":0,"cells":["Sheet s1","Wall","12.5","m","3"],"vals":[null,null,12.5,null,3],"ids":[0]},{"kind":"row","row":1,"cells":["Sheet s2","Floor","4","m²","2"],"vals":[null,null,4,null,2],"ids":[1]},{"kind":"row","row":2,"cells":["Sheet s1","Door","2","EA","2"],"vals":[null,null,2,null,2],"ids":[2]},{"kind":"total","cells":["Job total (3)","","","","7"],"vals":[null,null,null,null,7],"ids":[0,1,2],"count":3}],"note":"","count":3},"from":{"totals":true,"title":true,"headings":true},"active":true,"plan":[{"kind":"row","index":0},{"kind":"row","index":1},{"kind":"row","index":2}],"title":"Quantities by sheet list","groupedBy":null}"##
        ))
    );
    set_defaults(None);
    assert!(!has_defaults());
}
