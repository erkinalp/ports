//! `batchlink.js` against the JS module run under node: shapeOf, findCallouts (inline, worded, slashed, bare, a miss,
//! codes that are not sheets, the sheet's own number, a stacked bubble), sheetViews (a bubble with the sheet number
//! under it; the size-and-title rule; no views), resolveCallout with and without fixes, viewKey, linkViewFor and
//! planLinks (new/miss/keep/update/hand/broken and pickedView).

use cc_markup::batchlink::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn index1() -> cc_markup::textsearch::Index {
    let mut items: Vec<cc_markup::textsearch::Item> = Vec::new();
    items.push(cc_markup::textsearch::Item {
        str: "3/A-501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 500.0]),
        width: 35.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "5 / A501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 480.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "DETAIL 2 ON A-501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 460.0]),
        width: 85.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-201".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 440.0]),
        width: 25.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "R-19".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 420.0]),
        width: 20.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "W12".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 400.0]),
        width: 15.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-601".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 380.0]),
        width: 25.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-101".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 360.0]),
        width: 25.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "DETAIL 3 ON A-501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 340.0]),
        width: 85.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-501".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 300.0, 300.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "7".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 302.0, 316.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-201".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 500.0, 200.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-501".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 80.0, 900.0]),
        width: 60.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "1".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 82.0, 920.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "2".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 200.0, 500.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "WINDOW HEAD".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 220.0, 500.0]),
        width: 80.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "3".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 300.0, 800.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "5".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 80.0, 600.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "7".to_string(),
        transform: Some(vec![12.0, 0.0, 0.0, 12.0, 400.0, 600.0]),
        width: 8.0,
        has_eol: false,
    });
    cc_markup::textsearch::text_index(items)
}
fn index2() -> cc_markup::textsearch::Index {
    let mut items: Vec<cc_markup::textsearch::Item> = Vec::new();
    items.push(cc_markup::textsearch::Item {
        str: "3/A-501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 500.0]),
        width: 35.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "5 / A501".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 480.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-601".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 380.0]),
        width: 25.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "R-19".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 420.0]),
        width: 20.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "W12".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 100.0, 400.0]),
        width: 15.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "A-501".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 80.0, 900.0]),
        width: 60.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "1".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 106.0, 926.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "2".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 200.0, 500.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "WINDOW HEAD".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 220.0, 500.0]),
        width: 80.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "3".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 300.0, 800.0]),
        width: 8.0,
        has_eol: false,
    });
    cc_markup::textsearch::text_index(items)
}
fn index3() -> cc_markup::textsearch::Index {
    let mut items: Vec<cc_markup::textsearch::Item> = Vec::new();
    items.push(cc_markup::textsearch::Item {
        str: "note one".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 50.0, 50.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "note two".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 50.0, 70.0]),
        width: 40.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "note three".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 50.0, 90.0]),
        width: 50.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "2".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 200.0, 500.0]),
        width: 8.0,
        has_eol: false,
    });
    items.push(cc_markup::textsearch::Item {
        str: "WINDOW HEAD".to_string(),
        transform: Some(vec![16.0, 0.0, 0.0, 16.0, 220.0, 500.0]),
        width: 80.0,
        has_eol: false,
    });
    cc_markup::textsearch::text_index(items)
}
fn index4() -> cc_markup::textsearch::Index {
    let mut items: Vec<cc_markup::textsearch::Item> = Vec::new();
    items.push(cc_markup::textsearch::Item {
        str: "hello".to_string(),
        transform: Some(vec![10.0, 0.0, 0.0, 10.0, 10.0, 10.0]),
        width: 25.0,
        has_eol: false,
    });
    cc_markup::textsearch::text_index(items)
}

#[test]
fn the_batch_links() {
    assert_eq!(stringify(&shape_of("A-501")), stringify(&want(r##"{"prefix":"A","pattern":"-ddd"}"##)));
    assert_eq!(stringify(&shape_of("a5.01")), stringify(&want(r##"{"prefix":"A","pattern":"d.dd"}"##)));
    assert_eq!(stringify(&shape_of("R-19")), stringify(&want(r##"{"prefix":"R","pattern":"-dd"}"##)));
    assert_eq!(stringify(&shape_of("W12X26")), stringify(&want(r##"{"prefix":"W","pattern":"ddXdd"}"##)));
    assert_eq!(stringify(&shape_of("")), stringify(&want(r##"null"##)));
    assert_eq!(stringify(&shape_of("AB-123")), stringify(&want(r##"{"prefix":"AB","pattern":"-ddd"}"##)));
    assert_eq!(stringify(&shape_of("A")), stringify(&want(r##"{"prefix":"A","pattern":""}"##)));
    let sheets: Vec<String> = vec!["A-101".into(), "A-201".into(), "A-501".into()];
    let own = want(r##"["A-101","A-099"]"##);
    let idx = index1();
    assert_eq!(
        stringify(&Value::Array(find_callouts(&idx, &sheets, &own))),
        stringify(&want(
            r##"[{"start":0,"end":7,"ref":"3/A-501","detail":"3","no":"A-501","known":"A-501","box":[100,497.8,135,509]},{"start":8,"end":16,"ref":"5 / A501","detail":"5","no":"A-501","known":"A-501","box":[100,477.8,140,489]},{"start":17,"end":34,"ref":"DETAIL 2 ON A-501","detail":"2","no":"A-501","known":"A-501","box":[100,457.8,185,469]},{"start":35,"end":40,"ref":"A-201","detail":"","no":"A-201","known":"A-201","box":[100,437.8,125,449]},{"start":50,"end":55,"ref":"A-601","detail":"","no":"A-601","known":"","box":[100,377.8,125,389]},{"start":62,"end":79,"ref":"DETAIL 3 ON A-501","detail":"3","no":"A-501","known":"A-501","box":[100,337.8,185,349]},{"start":80,"end":85,"ref":"7/A-501","detail":"7","no":"A-501","known":"A-501","box":[300,297.36,340,326.8]},{"start":88,"end":93,"ref":"A-201","detail":"","no":"A-201","known":"A-201","box":[500,197.36,540,210.8]},{"start":94,"end":99,"ref":"A-501","detail":"","no":"A-501","known":"A-501","box":[80,897.36,140,910.8]}]"##
        ))
    );
    let idx2 = index2();
    let own2 = want(r##"["A-501"]"##);
    assert_eq!(
        stringify(&Value::Array(sheet_views(&idx2, &own2, None))),
        stringify(&want(r##"[{"id":"1","title":"","at":[110,931.6],"box":[80,883.6,210.8,940.4]}]"##))
    );
    let none = want("[]");
    assert_eq!(stringify(&Value::Array(sheet_views(&idx2, &none, Some(&want(r##"[0,0,1000,1000]"##))))), stringify(&want(r##"[]"##)));
    let idx3 = index3();
    assert_eq!(
        stringify(&Value::Array(sheet_views(&idx3, &none, None))),
        stringify(&want(r##"[{"id":"2","title":"WINDOW HEAD","at":[204,505.6],"box":[168,457.6,262.5,514.4]}]"##))
    );
    let idx4 = index4();
    assert_eq!(stringify(&Value::Array(sheet_views(&idx4, &none, None))), stringify(&want(r##"[]"##)));
    fn views_of(k: &str) -> Value {
        if k == "k3" {
            want(r##"[{"id":"3","box":[0,0,100,100],"at":[10,10]},{"id":"2","box":[0,0,50,50],"at":[5,5]}]"##)
        } else {
            want("[]")
        }
    }
    let sheets = want(
        r##"[{"key":"k1","sheetNo":"A-101","title":"Plan"},{"key":"k2","sheetNo":"A-201","title":"Elev"},{"key":"k3","sheetNo":"A-501","title":"Details"}]"##,
    );
    let no_fixes = want("{}");
    let fixes = want(r##"{"A601":"k2"}"##);
    assert_eq!(
        stringify(&resolve_callout(&want(r##"{"no":"A-501","detail":"3","ref":"3/A-501"}"##), &sheets, &views_of, &no_fixes)),
        stringify(&want(
            r##"{"target":{"key":"k3","sheetNo":"A-501","title":"Details"},"view":{"id":"3","box":[0,0,100,100],"at":[10,10]},"status":"ok"}"##
        ))
    );
    assert_eq!(
        stringify(&resolve_callout(&want(r##"{"no":"A-501","detail":"7","ref":"7/A-501"}"##), &sheets, &views_of, &no_fixes)),
        stringify(&want(r##"{"target":{"key":"k3","sheetNo":"A-501","title":"Details"},"view":null,"status":"no-view"}"##))
    );
    assert_eq!(
        stringify(&resolve_callout(&want(r##"{"no":"A-601","detail":"2","ref":"2/A-601"}"##), &sheets, &views_of, &no_fixes)),
        stringify(&want(r##"{"target":null,"view":null,"status":"no-sheet"}"##))
    );
    assert_eq!(
        stringify(&resolve_callout(&want(r##"{"no":"A-601","detail":"2","ref":"2/A-601"}"##), &sheets, &views_of, &fixes)),
        stringify(&want(r##"{"target":{"key":"k2","sheetNo":"A-201","title":"Elev"},"view":null,"status":"no-view"}"##))
    );
    assert_eq!(
        stringify(&resolve_callout(&want(r##"{"no":"A-101","detail":"","ref":"A-101"}"##), &sheets, &views_of, &no_fixes)),
        stringify(&want(r##"{"target":{"key":"k1","sheetNo":"A-101","title":"Plan"},"view":null,"status":"ok"}"##))
    );
    assert_eq!(view_key(&want(r##"{"id":"3","box":[1.4,2.5,-3.6,4.5]}"##)), "3@1,3,-4,5");
    assert_eq!(view_key(&want(r##"{"id":"3"}"##)), "3");
    assert_eq!(view_key(&Value::Null), "");
    assert_eq!(
        stringify(&link_view_for(&want(r##"{"ref":"  3 / A-501  "}"##), &want(r##"{"id":"3","box":[1,2,3,4]}"##))),
        stringify(&want(r##"{"id":"3","box":[1,2,3,4],"ref":"3 / A-501"}"##))
    );
    assert_eq!(
        stringify(&link_view_for(&want(r##"{"detail":"5","ref":""}"##), &want(r##"null"##))),
        stringify(&want(r##"{"id":"5","box":null,"ref":""}"##))
    );
    assert_eq!(
        stringify(&link_view_for(
            &want(r##"{"ref":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"}"##),
            &want(r##"{"id":"","box":null}"##)
        )),
        stringify(&want(r##"{"id":"","box":null,"ref":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"}"##))
    );
    let mut rows = want(
        r##"[{"box":[200,200,240,240],"target":null,"view":null,"status":"no-sheet","detail":"2","ref":"2/A-601"},{"box":[95,495,140,525],"target":{"key":"k3","sheetNo":"A-501","title":"Details"},"view":{"id":"3","box":[0,0,100,100],"at":[10,10]},"status":"ok","detail":"3","ref":"3/A-501"},{"box":[10,10,40,40],"target":{"key":"k3","sheetNo":"A-501"},"view":null,"status":"ok","detail":"","ref":"A-501"},{"box":[50,50,80,80],"target":{"key":"k2","sheetNo":"A-201"},"view":null,"status":"ok","detail":"","ref":"A-201"},{"box":[100,100,130,130],"target":{"key":"k3","sheetNo":"A-501"},"view":null,"status":"no-view","detail":"9","ref":"9/A-501"}]"##,
    );
    let ex = want(
        r##"[{"id":"e1","box":[90,490,150,530],"link":"A-501","linkView":{"id":"3","box":[0,0,100,100],"ref":"3/A-501"},"resolves":true},{"id":"e2","box":[5,5,45,45],"link":"A-501","linkView":{"ref":""},"resolves":true},{"id":"e3","box":[45,45,85,85],"link":"A-101","linkView":{"id":"","box":null,"ref":"A-201"},"resolves":true},{"id":"e4","box":[95,95,135,135],"link":"A-501","linkView":{"id":"2","box":null,"ref":"9/A-501"},"resolves":false}]"##,
    );
    let planned = plan_links(&mut rows, &ex);
    assert_eq!(
        stringify(&planned),
        stringify(&want(
            r##"[{"box":[200,200,240,240],"target":null,"view":null,"status":"no-sheet","detail":"2","ref":"2/A-601","existing":null,"action":"miss"},{"box":[95,495,140,525],"target":{"key":"k3","sheetNo":"A-501","title":"Details"},"view":{"id":"3","box":[0,0,100,100],"at":[10,10]},"status":"ok","detail":"3","ref":"3/A-501","existing":"e1","pickedView":"","action":"keep"},{"box":[10,10,40,40],"target":{"key":"k3","sheetNo":"A-501"},"view":null,"status":"ok","detail":"","ref":"A-501","existing":"e2","action":"hand"},{"box":[50,50,80,80],"target":{"key":"k2","sheetNo":"A-201"},"view":null,"status":"ok","detail":"","ref":"A-201","existing":"e3","pickedView":"","action":"update"},{"box":[100,100,130,130],"target":{"key":"k3","sheetNo":"A-501"},"view":null,"status":"no-view","detail":"9","ref":"9/A-501","existing":"e4","pickedView":"2","action":"update"}]"##
        ))
    );
}
