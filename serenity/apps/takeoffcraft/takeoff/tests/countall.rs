//! `legend.js`, `match.js` and `countall.js` (the pure parts) against the JS modules run under node: groupLabels,
//! likeness, the render scales, keepBest/tally/decide at thresholds, without, planItems, sheetLinks, suppress and
//! workScale.

use cc_takeoff::countall::{decide, plan_items, sheet_links, without};
use cc_takeoff::jv::stringify;
use cc_takeoff::legend::*;
use cc_takeoff::matchbox::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_counts() {
    // the legend text → labels
    let items = want(
        r##"[{"str":"Fire ","x0":0,"y0":0,"x1":30,"y1":10},{"str":"door","x0":32,"y0":0,"x1":60,"y1":10},{"str":"FD-1","x0":4,"y0":12,"x1":30,"y1":22},{"str":"Window","x0":100,"y0":50,"x1":150,"y1":60},{"str":"","x0":200,"y0":0,"x1":210,"y1":10},{"str":"Bad","x0":5,"y0":5,"x1":5,"y1":5}]"##,
    );
    assert_eq!(
        stringify(&Value::Array(group_labels(&items.as_array().cloned().unwrap_or_default()))),
        stringify(&want(
            r##"[{"x0":0,"y0":0,"x1":60,"y1":22,"text":"Fire door FD-1"},{"x0":100,"y0":50,"x1":150,"y1":60,"text":"Window"}]"##
        ))
    );
    // likeness of small templates
    let t = |w: u64, h: u64, data: &[f64]| json!({ "w": w, "h": h, "data": data });
    let a = t(2, 2, &[1.0, 0.0, 0.0, 1.0]);
    let b = t(2, 2, &[0.0, 1.0, 1.0, 0.0]);
    let z = t(2, 2, &[0.0, 0.0, 0.0, 0.0]);
    let wide = json!({ "w": 3, "h": 2, "data": [1.0, 1.0, 0.0, 0.0, 0.0, 0.0] });
    let lk = [likeness(&a, &a), likeness(&a, &b), likeness(&a, &z), likeness(&t(2, 2, &[1.0, 1.0, 0.0, 0.0]), &wide)];
    assert_eq!(stringify(&json!(lk)), stringify(&want(r##"[1,0.42857142857142855,0,1]"##)));
    // render scales and the working scale
    let sc =
        [render_scales(18.0, 1.0, 2.0), render_scales(18.0, 1.0, 1.005), render_scales(18.0, 0.0, 2.0), render_scales(18.0, 2.0, 1.99)];
    assert_eq!(stringify(&json!(sc)), stringify(&want(r##"[[36,18],[18],[18],[18]]"##)));
    let run = [
        run_scale(&want(r##"[{"w":100,"h":50},{"w":20,"h":40}]"##).as_array().cloned().unwrap_or_default(), 18.0),
        run_scale(&[], 18.0),
        run_scale(&want(r##"[{"w":2,"h":2}]"##).as_array().cloned().unwrap_or_default(), 18.0),
        run_scale(&want(r##"[{"w":100,"h":100},{"w":40,"h":60}]"##).as_array().cloned().unwrap_or_default(), 20.0),
    ];
    assert_eq!(stringify(&json!(run)), stringify(&want(r##"[0.45,1,4,0.3333333333333333]"##)));
    // keepBest and tally at one threshold
    let hits = want(
        r##"[{"entry":"a","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9},{"entry":"a","sheet":"s1","x":1,"y":1,"w":10,"h":10,"score":0.8},{"entry":"a","sheet":"s2","x":50,"y":50,"w":10,"h":10,"score":0.7},{"entry":"b","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.85},{"entry":"b","sheet":"s2","x":60,"y":60,"w":10,"h":10,"score":0.6},{"entry":"c","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.95}]"##,
    );
    let th = |_e: &str| 0.5f64;
    let kb = keep_best(&hits.as_array().cloned().unwrap_or_default(), &th);
    assert_eq!(
        stringify(&kb),
        stringify(&want(
            r##"{"kept":[{"entry":"c","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.95},{"entry":"a","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9},{"entry":"a","sheet":"s2","x":50,"y":50,"w":10,"h":10,"score":0.7},{"entry":"b","sheet":"s2","x":60,"y":60,"w":10,"h":10,"score":0.6}],"mixed":[["a|b",1]]}"##
        ))
    );
    let kept = kb.get("kept").and_then(Value::as_array).cloned().unwrap_or_default();
    let tal = tally(&kept);
    assert_eq!(
        stringify(&tal),
        stringify(&want(
            r##"{"total":{"c":1,"a":2,"b":1},"bySheet":{"c":{"s1":1},"a":{"s1":1,"s2":1},"b":{"s2":1}},"sheets":["s1","s2"],"all":4}"##
        ))
    );
    // decide at a number threshold and at one per symbol
    let d05 = decide(&hits.as_array().cloned().unwrap_or_default(), &th);
    assert_eq!(
        stringify(&d05),
        stringify(&want(
            r##"{"kept":[{"entry":"c","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.95},{"entry":"a","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9},{"entry":"a","sheet":"s2","x":50,"y":50,"w":10,"h":10,"score":0.7},{"entry":"b","sheet":"s2","x":60,"y":60,"w":10,"h":10,"score":0.6}],"mixed":[["a|b",1]],"tally":{"total":{"c":1,"a":2,"b":1},"bySheet":{"c":{"s1":1},"a":{"s1":1,"s2":1},"b":{"s2":1}},"sheets":["s1","s2"],"all":4}}"##
        ))
    );
    let th08 = |_e: &str| 0.8f64;
    let d08 = decide(&hits.as_array().cloned().unwrap_or_default(), &th08);
    assert_eq!(
        stringify(&d08),
        stringify(&want(
            r##"{"kept":[{"entry":"c","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.95},{"entry":"a","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9}],"mixed":[["a|b",1]],"tally":{"total":{"c":1,"a":1},"bySheet":{"c":{"s1":1},"a":{"s1":1}},"sheets":["s1"],"all":2}}"##
        ))
    );
    let thfn = |e: &str| if e == "b" { 0.8 } else { 0.6 };
    let df = decide(&hits.as_array().cloned().unwrap_or_default(), &thfn);
    assert_eq!(
        stringify(df.get("kept").unwrap_or(&Value::Null)),
        stringify(&want(
            r##"[{"entry":"c","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.95},{"entry":"a","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9},{"entry":"a","sheet":"s2","x":50,"y":50,"w":10,"h":10,"score":0.7}]"##
        ))
    );
    assert_eq!(stringify(df.get("mixed").unwrap_or(&Value::Null)), stringify(&want(r##"[["a|b",1]]"##)));
    // the finds a person turned off
    let w = without(&kept, &[1, 3]);
    let triples: Vec<Value> = w
        .iter()
        .map(|h| {
            json!([
                h.get("entry").cloned().unwrap_or(Value::Null),
                h.get("sheet").cloned().unwrap_or(Value::Null),
                h.get("score").cloned().unwrap_or(Value::Null)
            ])
        })
        .collect();
    assert_eq!(stringify(&Value::Array(triples)), stringify(&want(r##"[["c","s1",0.95],["a","s2",0.7]]"##)));
    // what accepting adds
    let kept2 = want(
        r##"[{"entry":"e1","sheet":"s1","x":0,"y":0,"w":10,"h":10,"score":0.9,"center":[5,5]},{"entry":"e1","sheet":"s2","x":50,"y":50,"w":10,"h":10,"score":0.9,"center":[55,55]},{"entry":"e2","sheet":"s1","x":200,"y":200,"w":10,"h":10,"score":0.9,"center":[205,205]},{"entry":"e2","sheet":"s2","x":300,"y":300,"w":10,"h":10,"score":0.9,"center":[305,305]}]"##,
    );
    let entries = want(
        r##"[{"id":"e1","name":"Door","tpl":{}},{"id":"e2","name":"","tpl":{}},{"id":"e3","name":"Skip","problem":"x"},{"id":"e4","name":"Window","on":false}]"##,
    );
    let existing = want(
        r##"[{"id":"i1","type":"count","name":"Door"},{"id":"i2","type":"count","name":"Window"},{"id":"i3","type":"linear","name":"Door"}]"##,
    );
    let marks = want(r##"[{"item":"i1","sheet":"s1","pts":[[5.2,5.2]]},{"item":"i2","sheet":"s2","pts":[[305.5,305.5]]}]"##);
    let plan = plan_items(
        &entries.as_array().cloned().unwrap_or_default(),
        &kept2.as_array().cloned().unwrap_or_default(),
        &existing.as_array().cloned().unwrap_or_default(),
        &marks.as_array().cloned().unwrap_or_default(),
        0.0,
    );
    assert_eq!(
        stringify(&Value::Array(plan)),
        stringify(&want(
            r##"[{"entry":"e1","name":"Door","item":"i1","marks":[{"sheet":"s2","pts":[[55,55]]}],"already":1},{"entry":"e2","name":"Symbol e2","item":null,"marks":[{"sheet":"s1","pts":[[205,205]]},{"sheet":"s2","pts":[[305,305]]}],"already":0}]"##
        ))
    );
    let plan2 = plan_items(
        &entries.as_array().cloned().unwrap_or_default(),
        &kept2.as_array().cloned().unwrap_or_default(),
        &existing.as_array().cloned().unwrap_or_default(),
        &marks.as_array().cloned().unwrap_or_default(),
        2.0,
    );
    assert_eq!(
        stringify(&Value::Array(plan2)),
        stringify(&want(
            r##"[{"entry":"e1","name":"Door","item":"i1","marks":[{"sheet":"s2","pts":[[55,55]]}],"already":1},{"entry":"e2","name":"Symbol e2","item":null,"marks":[{"sheet":"s1","pts":[[205,205]]},{"sheet":"s2","pts":[[305,305]]}],"already":0}]"##
        ))
    );
    // the links under a symbol
    let order = vec!["s1".to_string(), "s2".to_string(), "s3".to_string()];
    let titled = |k: &str| format!("T-{k}");
    assert!(sheet_links("e1", &tal, &order, &titled).is_empty());
    let links_a = sheet_links("a", &tal, &order, &titled);
    assert_eq!(
        stringify(&Value::Array(links_a)),
        stringify(&want(r##"[{"sheet":"s1","title":"T-s1","n":1},{"sheet":"s2","title":"T-s2","n":1}]"##))
    );
    // suppress and workScale
    let supp = suppress(
        &want(
            r##"[{"sheet":"s","x":0,"y":0,"w":10,"h":10,"score":0.9},{"sheet":"s","x":1,"y":1,"w":10,"h":10,"score":0.95},{"sheet":"s","x":100,"y":100,"w":10,"h":10,"score":0.6},{"sheet":"s2","x":0,"y":0,"w":10,"h":10,"score":0.7}]"##,
        )
        .as_array()
        .cloned()
        .unwrap_or_default(),
        0.5,
        0.25,
    );
    assert_eq!(
        stringify(&Value::Array(supp)),
        stringify(&want(
            r##"[{"sheet":"s","x":1,"y":1,"w":10,"h":10,"score":0.95},{"sheet":"s2","x":0,"y":0,"w":10,"h":10,"score":0.7},{"sheet":"s","x":100,"y":100,"w":10,"h":10,"score":0.6}]"##
        ))
    );
    let work = [work_scale(100.0, 50.0, 40.0), work_scale(2.0, 2.0, 40.0), work_scale(100.0, 100.0, 100.0)];
    assert_eq!(stringify(&json!(work)), stringify(&want(r##"[0.4,4,1]"##)));
}

#[test]
fn run_count_all_driver() {
    use cc_takeoff::countall::{CountAll, blank, run_count_all};
    use cc_takeoff::legend::search_sheet;
    use cc_takeoff::matchbox::Raster;
    let img = Raster {
        w: 5,
        h: 5,
        data: vec![0., 0., 0., 0., 0., 0., 0., 1., 0., 0., 0., 1., 1., 1., 0., 0., 0., 1., 0., 0., 0., 0., 0., 0., 0.],
    };
    let tpl = json!({"w": 3, "h": 3, "data": [0, 0, 0, 0, 1, 0, 0, 1, 1]});
    let sheets = vec![json!({"key": "s1", "width": 100, "height": 100}), json!({"key": "s2", "width": 100000, "height": 100000})];
    let entries = vec![json!({"id": "e1", "name": "Door", "tpl": tpl, "turns": [0, 90]})];
    let ft_of = |_: &str| -> Option<f64> { None };
    let rasterize =
        |sh: &Value, _wt: f64| -> Raster { if sh.get("key").and_then(Value::as_str) == Some("s2") { img.clone() } else { img.clone() } };
    let unit = |_sh: &Value, _wt: f64, x: f64, y: f64| -> (f64, f64) { (x, y) };
    let search = |im: &Raster, jobs: &[Value]| -> Value { search_sheet(im, jobs, None, Some([0.4, 2.5]), 0) };
    let on_progress = |_p: f64, _k: &str| {};
    let stop = || true;
    let now = || 1.0;
    let c = CountAll {
        sheets: &sheets,
        entries: &entries,
        w: 1.0,
        legend: None,
        ft_of: &ft_of,
        rasterize: &rasterize,
        unit: &unit,
        search: &search,
        on_progress: &on_progress,
        stop: &stop,
        any_angle: false,
        now_ms: &now,
        parallel: 1,
    };
    let out = run_count_all(&c);
    assert_eq!(out.get("stopped"), Some(&json!(true)));
    assert_eq!(out.get("searched"), Some(&json!(0)));
    let stop2 = || false;
    let c2 = CountAll {
        sheets: &sheets[..1],
        entries: &entries,
        w: 1.0,
        legend: None,
        ft_of: &ft_of,
        rasterize: &rasterize,
        unit: &unit,
        search: &search,
        on_progress: &on_progress,
        stop: &stop2,
        any_angle: false,
        now_ms: &now,
        parallel: 1,
    };
    let out2 = run_count_all(&c2);
    assert_eq!(out2.get("searched"), Some(&json!(1)));
    let hits = out2.get("hits").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].get("entry").and_then(Value::as_str), Some("e1"));
    assert_eq!((hits[0].get("x").and_then(Value::as_f64), hits[0].get("y").and_then(Value::as_f64)), (Some(1.0), Some(0.0)));
    // blank clears the box
    let mut im = img.clone();
    blank(&mut im, &json!({"x": 1, "y": 0, "w": 2, "h": 3}), 0.0);
    assert_eq!(im.data[1], 0.0);
    assert_eq!(im.data[2], 0.0);
}
