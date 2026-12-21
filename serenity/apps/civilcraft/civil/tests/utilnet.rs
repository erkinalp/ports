//! utilnet.js (C12): the utility services and layers, the cleaner, the Overpass reader, crossings, trenches, the plan
//! items and the IFC model — against the reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::utilnet::{
    ATTRIBUTION, NODE_KINDS, clean_utilities, crossings, crossings_along, defaults, diameter_mm, empty_utilities, from_overpass, ifc_model,
    layer_defs, run_length, scene_items, services, trench,
};
use serde_json::{Value, json};

fn pj(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

const ELEMENTS: &str = r#"[
 {"type":"node","id":1,"lat":10.5,"lon":20.25,"tags":{"emergency":"fire_hydrant","name":"Hydrant A"}},
 {"type":"node","id":2,"lat":11,"lon":21,"tags":{"manhole":"drain"}},
 {"type":"node","id":3,"lat":11,"lon":21,"tags":{"manhole":"yes","operator":"MW"}},
 {"type":"node","id":4,"lat":11,"lon":21,"tags":{"man_made":"pipeline","pipeline":"valve","substance":"oil"}},
 {"type":"node","id":5,"lat":11,"lon":21,"tags":{"manhole":"telecom"}},
 {"type":"node","id":6,"lat":11,"lon":21,"tags":{"highway":"crossing"}},
 {"type":"node","id":7,"lon":21,"tags":{"emergency":"fire_hydrant"}},
 {"type":"node","id":8,"lat":12,"lon":22},
 {"type":"way","id":20,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"man_made":"pipeline","substance":"sewage","diameter":"4 in","depth":"2 m","material":"PVC"}},
 {"type":"way","id":21,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20.5}],"tags":{"man_made":"pipeline","substance":"rainwater","diameter":"300","name":"Storm A"}},
 {"type":"way","id":22,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"power":"line"}},
 {"type":"way","id":23,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"power":"minor_line","location":"overhead"}},
 {"type":"way","id":24,"geometry":[{"lat":10,"lon":20}],"tags":{"man_made":"pipeline","substance":"water"}},
 {"type":"way","id":25,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"man_made":"pipeline","substance":"oil"}},
 {"type":"way","id":26,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"waterway":"drain","depth":"3 ft","diameter":"18\u0027"}},
 {"type":"way","id":27,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"telecom":"line"}},
 {"type":"way","id":28,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"highway":"residential"}},
 {"type":"relation","id":30,"tags":{"name":"R"}},
 {"type":"way","id":31,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}]},
 {"type":"way","id":32,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"man_made":"pipeline","substance":"gas","diameter":"0.3 m","depth":"1.5"}},
 {"type":"way","id":33,"geometry":[{"lat":10,"lon":20},{"lat":11,"lon":20}],"tags":{"man_made":"pipeline"}},
 {"type":"way","id":34,"geometry":[{"lat":10,"lon":20},{"lat":"x","lon":20},{"lat":12,"lon":21}],"tags":{"man_made":"pipeline","substance":"drinking_water","location":"overground"}},
 {"type":"way","id":35,"geometry":[{"lat":10,"lon":20},{"lat":12,"lon":21}],"tags":{"man_made":"pipeline","substance":"drinking_water","depth":"2.5 ft"}}
]"#;

const FO_RUNS: &str = r#"[
 {"id":"ur1","service":"sewer","name":"","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}],"material":"PVC","size":101.6,"depth":6.561679790026246,"owner":"","source":"osm","osm":"way/20"},
 {"id":"ur2","service":"storm","name":"Storm A","pts":[{"x":2000,"y":1000},{"x":2050,"y":1100}],"material":"","size":300,"depth":3.5,"owner":"","source":"osm","osm":"way/21"},
 {"id":"ur3","service":"storm","name":"","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}],"material":"","size":5486.400000000001,"depth":3,"owner":"","source":"osm","osm":"way/26"},
 {"id":"ur4","service":"telecom","name":"","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}],"material":"","size":0,"depth":3.5,"owner":"","source":"osm","osm":"way/27"},
 {"id":"ur5","service":"gas","name":"","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}],"material":"","size":300,"depth":4.921259842519685,"owner":"","source":"osm","osm":"way/32"},
 {"id":"ur6","service":"water","name":"","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}],"material":"","size":0,"depth":3.5,"owner":"","source":"osm","osm":"way/33"},
 {"id":"ur7","service":"water","name":"","pts":[{"x":2000,"y":1000},{"x":2100,"y":1200}],"material":"","size":0,"depth":2.5,"owner":"","source":"osm","osm":"way/35"}
]"#;

const FO_NODES: &str = r#"[
 {"id":"un1","service":"water","kind":"hydrant","name":"Hydrant A","x":2025,"y":1050,"depth":0,"owner":"","source":"osm","osm":"node/1"},
 {"id":"un2","service":"storm","kind":"manhole","name":"","x":2100,"y":1100,"depth":0,"owner":"","source":"osm","osm":"node/2"},
 {"id":"un3","service":"sewer","kind":"manhole","name":"","x":2100,"y":1100,"depth":0,"owner":"MW","source":"osm","osm":"node/3"},
 {"id":"un4","service":"water","kind":"valve","name":"","x":2100,"y":1100,"depth":0,"owner":"","source":"osm","osm":"node/4"},
 {"id":"un5","service":"telecom","kind":"manhole","name":"","x":2100,"y":1100,"depth":0,"owner":"","source":"osm","osm":"node/5"}
]"#;

const FO2_RUNS: &str = r#"[
 {"id":"urX7","service":"sewer","depth":2,"size":101.6,"name":"","material":"PVC","owner":"","source":"osm","osm":"way/20","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}]},
 {"id":"urX7","service":"storm","depth":1,"size":300,"name":"Storm A","material":"","owner":"","source":"osm","osm":"way/21","pts":[{"x":2000,"y":1000},{"x":2050,"y":1100}]},
 {"id":"urX7","service":"storm","depth":0.9144000000000001,"size":5486.400000000001,"name":"","material":"","owner":"","source":"osm","osm":"way/26","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}]},
 {"id":"urX7","service":"telecom","depth":1,"size":0,"name":"","material":"","owner":"","source":"osm","osm":"way/27","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}]},
 {"id":"urX7","service":"gas","depth":1.5,"size":300,"name":"","material":"","owner":"","source":"osm","osm":"way/32","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}]},
 {"id":"urX7","service":"water","depth":1,"size":0,"name":"","material":"","owner":"","source":"osm","osm":"way/33","pts":[{"x":2000,"y":1000},{"x":2000,"y":1100}]},
 {"id":"urX7","service":"water","depth":0.762,"size":0,"name":"","material":"","owner":"","source":"osm","osm":"way/35","pts":[{"x":2000,"y":1000},{"x":2100,"y":1200}]}
]"#;

const RUNS: &str = r#"[
 {"id":"ur1","service":"water","name":"W","pts":[{"x":0,"y":0},{"x":10,"y":0}],"size":150,"depth":1.2},
 {"id":"ur2","service":"sewer","name":"S","pts":[{"x":5,"y":-5},{"x":5,"y":5}],"size":200,"depth":2},
 {"id":"ur1","service":"water","name":"W","pts":[{"x":0,"y":0},{"x":10,"y":0}],"size":150,"depth":1.2}
]"#;

const U: &str = r#"{
 "runs":[
  {"id":"ur1","service":"water","pts":[{"x":0,"y":0},{"x":10,"y":0}],"size":150,"depth":1.2,"source":"osm","osm":"way/1","name":"Main A","material":"DI","owner":"City"},
  {"id":"ur2","service":"power","pts":[{"x":0,"y":5},{"x":10,"y":5}],"size":0,"depth":1,"source":"drawn","name":"","material":"","owner":""}
 ],
 "nodes":[
  {"id":"un1","service":"water","kind":"hydrant","name":"H1","x":3,"y":4,"depth":1.5,"owner":"City","source":"osm","osm":"node/9"},
  {"id":"un2","service":"sewer","kind":"manhole","name":"","x":7,"y":7,"depth":3,"owner":"","source":"drawn"}
 ],
 "osm":{"attribution":"© OpenStreetMap contributors (ODbL)","importedAt":"2026-01-01","count":2}
}"#;

#[test]
fn the_utility_services_cleaner_overpass_crossings_trenches_and_items() {
    assert_eq!(ATTRIBUTION, "© OpenStreetMap contributors (ODbL)");
    assert_eq!(NODE_KINDS, ["hydrant", "manhole", "valve", "chamber", "cabinet"]);
    same(
        &services(),
        &pj(
            r#"{"water":{"cable":false,"aci":5,"layer":"U-WATR"},"sewer":{"cable":false,"aci":3,"layer":"U-SEWR"},"storm":{"cable":false,"aci":4,"layer":"U-STRM"},"gas":{"cable":false,"aci":2,"layer":"U-GASS"},"power":{"cable":true,"aci":1,"layer":"U-POWR"},"telecom":{"cable":true,"aci":6,"layer":"U-TELC"}}"#,
        ),
        "SERVICES",
    );
    same(
        &layer_defs(),
        &pj(
            r#"[["U-WATR-RUN","un.layer.water",5],["U-SEWR-RUN","un.layer.sewer",3],["U-STRM-RUN","un.layer.storm",4],["U-GASS-RUN","un.layer.gas",2],["U-POWR-RUN","un.layer.power",1],["U-TELC-RUN","un.layer.telecom",6],["U-WATR-NODE","un.layer.water.node",5],["U-SEWR-NODE","un.layer.sewer.node",3],["U-STRM-NODE","un.layer.storm.node",4],["U-GASS-NODE","un.layer.gas.node",2],["U-POWR-NODE","un.layer.power.node",1],["U-TELC-NODE","un.layer.telecom.node",6],["U-OSM-TEXT","un.layer.attr",8]]"#,
        ),
        "LAYER_DEFS",
    );
    same(
        &defaults(),
        &pj(r#"{"depth":{"ft":3.5,"m":1},"size":100,"clearance":{"ft":0.5,"m":0.15},"minClear":{"ft":1,"m":0.3}}"#),
        "DEFAULTS",
    );
    same(&empty_utilities(), &pj(r#"{"runs":[],"nodes":[]}"#), "emptyUtilities");
    // ---- diameterMm and runLength
    let dm: Vec<f64> = vec![
        json!("100"),
        json!("4 in"),
        json!("0.3 m"),
        json!("30cm"),
        json!(" 6 \" "),
        json!("8ft"),
        json!("2'"),
        json!("abc"),
        Value::Null,
        json!(""),
        json!("1,5 m"),
        json!(250),
    ]
    .iter()
    .map(|v| diameter_mm(Some(v)))
    .collect();
    near_same(&json!(dm), &pj("[100,101.6,300,300,152.39999999999998,2438.4,609.6,0,0,0,1500,250]"), 1e-9, "diameterMm");
    near_same(
        &json!([run_length(&pj(r#"{"pts":[{"x":0,"y":0},{"x":3,"y":4},{"x":3,"y":12}]}"#)), run_length(&pj(r#"{"pts":[{"x":0,"y":0}]}"#))]),
        &pj("[13,0]"),
        1e-12,
        "runLength",
    );
    // ---- cleanUtilities
    let raw = pj(r#"{"runs":[
        {"id":"ur1","service":"water","name":"Main\u0001 A","pts":[{"x":0,"y":0},{"x":10,"y":0}],"material":"DI","size":150,"depth":1.2,"owner":"City","source":"osm","osm":"way/1"},
        {"id":"ur2","service":"sewer","pts":[{"x":0,"y":5},{"x":10,"y":5}],"size":5000,"depth":250},
        {"id":"ur3","service":"nope","pts":[{"x":0,"y":0},{"x":1,"y":0}]},
        {"id":"bad","service":"gas","pts":[{"x":0,"y":0},{"x":1,"y":0}]},
        {"id":"ur1","service":"storm","pts":[{"x":0,"y":0},{"x":1,"y":0}]},
        {"id":"ur4","service":"power","pts":[{"x":0,"y":0},{"x":1,"y":"x"}]},
        {"id":"ur5","service":"telecom","pts":[{"x":0,"y":0},{"x":4,"y":0}],"depth":-2,"source":"drawn"}
    ],"nodes":[
        {"id":"un1","service":"water","kind":"hydrant","name":"H1","x":3,"y":4,"depth":1.5,"owner":"City","source":"osm","osm":"node/9"},
        {"id":"un2","service":"sewer","kind":"manhole","x":7,"y":7,"depth":3},
        {"id":"un3","service":"water","kind":"chamber","x":7,"y":7},
        {"id":"un1","service":"gas","kind":"valve","x":1,"y":1},
        {"id":"un4","service":"power","kind":"cabinet","x":"x","y":1}
    ],"osm":{"importedAt":"2026-01-01\u0002","count":42}}"#);
    let cft = pj(r#"{"runs":[
        {"id":"ur1","service":"water","name":"Main  A","pts":[{"x":0,"y":0},{"x":10,"y":0}],"material":"DI","size":150,"depth":1.2,"owner":"City","source":"osm","osm":"way/1"},
        {"id":"ur2","service":"sewer","name":"","pts":[{"x":0,"y":5},{"x":10,"y":5}],"material":"","size":0,"depth":3.5,"owner":"","source":"drawn"},
        {"id":"ur5","service":"telecom","name":"","pts":[{"x":0,"y":0},{"x":4,"y":0}],"material":"","size":0,"depth":3.5,"owner":"","source":"drawn"}
    ],"nodes":[
        {"id":"un1","service":"water","kind":"hydrant","name":"H1","x":3,"y":4,"depth":1.5,"owner":"City","source":"osm","osm":"node/9"},
        {"id":"un2","service":"sewer","kind":"manhole","name":"","x":7,"y":7,"depth":3,"owner":"","source":"drawn"},
        {"id":"un3","service":"water","kind":"chamber","name":"","x":7,"y":7,"depth":0,"owner":"","source":"drawn"}
    ],"osm":{"attribution":"© OpenStreetMap contributors (ODbL)","importedAt":"2026-01-01","count":42}}"#);
    same(&clean_utilities(Some(&raw), "ft"), &cft, "cleanUtilities ft: three runs, three nodes, the attribution");
    let mut cm = cft.clone();
    cm["runs"][1]["depth"] = json!(1);
    cm["runs"][2]["depth"] = json!(1);
    same(&clean_utilities(Some(&raw), "m"), &cm, "cleanUtilities m: the default depth 1");
    same(&clean_utilities(None, "ft"), &pj(r#"{"runs":[],"nodes":[]}"#), "cleanUtilities(null)");
    same(&clean_utilities(Some(&json!("x")), "m"), &pj(r#"{"runs":[],"nodes":[]}"#), "cleanUtilities of a string");
    same(
        &clean_utilities(Some(&pj(r#"{"runs":[],"nodes":[],"osm":{"count":"x"}}"#)), "ft"),
        &pj(r#"{"runs":[],"nodes":[],"osm":{"attribution":"© OpenStreetMap contributors (ODbL)","importedAt":"","count":0}}"#),
        "the attribution block with no importedAt and a bad count",
    );
    // ---- fromOverpass
    let els = pj(ELEMENTS);
    let to_p = |lon: f64, lat: f64| Some((lon * 100.0, lat * 100.0));
    let fo = from_overpass(Some(&json!({ "elements": els })), &to_p, "ft", None);
    near_same(&fo["runs"], &pj(FO_RUNS), 1e-9, "fromOverpass ft: seven runs (the overground / oil / highway / one-point ways skipped)");
    near_same(&fo["nodes"], &pj(FO_NODES), 1e-9, "fromOverpass ft: five nodes (the oil valve is water, the highway node is skipped)");
    let sk: Vec<(&str, f64)> = fo["skipped"]
        .as_object()
        .map(|o| o.iter().map(|(k, v)| (k.as_str(), v.as_f64().unwrap_or(f64::NAN))).collect())
        .unwrap_or_default();
    assert_eq!(
        sk,
        vec![
            ("node-kind", 1.0),
            ("element", 2.0),
            ("notags", 2.0),
            ("overground", 3.0),
            ("geometry", 1.0),
            ("substance", 1.0),
            ("way-kind", 1.0)
        ],
        "fromOverpass: the skipped counters in the order they first occurred",
    );
    same(&fo["attribution"], &json!(ATTRIBUTION), "the attribution");
    let nid = |p: &str| format!("{p}X{}", if p == "ur" { 7 } else { 9 });
    let fo2 = from_overpass(Some(&json!({ "elements": els })), &to_p, "m", Some(&nid));
    let mapped: Vec<Value> = fo2["runs"]
        .as_array()
        .map(|a| a.iter().map(|r| json!({ "id": r["id"], "service": r["service"], "depth": r["depth"], "size": r["size"], "name": r["name"], "material": r["material"], "owner": r["owner"], "source": r["source"], "osm": r["osm"], "pts": r["pts"] })).collect())
        .unwrap_or_default();
    near_same(
        &Value::Array(mapped),
        &pj(FO2_RUNS),
        1e-9,
        "fromOverpass m: the depths in metres, the nextId ids (the same id each call, as the JS)",
    );
    let nids: Vec<Value> = fo2["nodes"].as_array().map(|a| a.iter().map(|n| n["id"].clone()).collect()).unwrap_or_default();
    near_same(&Value::Array(nids), &pj(r#"["unX9","unX9","unX9","unX9","unX9"]"#), 1e-9, "fromOverpass: the node ids from nextId");
    same(
        &from_overpass(None, &to_p, "ft", None),
        &pj(r#"{"runs":[],"nodes":[],"skipped":{},"attribution":"© OpenStreetMap contributors (ODbL)"}"#),
        "fromOverpass(null)",
    );
    let none_p = |_lon: f64, _lat: f64| None;
    same(
        &from_overpass(
            Some(&pj(r#"{"elements":[{"type":"node","id":1,"lat":1,"lon":1,"tags":{"emergency":"fire_hydrant"}}]}"#)),
            &none_p,
            "ft",
            None,
        )["skipped"],
        &pj(r#"{"no-position":1}"#),
        "a node that cannot be placed",
    );
    same(&from_overpass(Some(&pj(r#"{"elements":[]}"#)), &to_p, "ft", None)["skipped"], &pj("{}"), "no elements: nothing skipped");
    // ---- crossings and crossingsAlong
    let runs = pj(RUNS);
    let z0 = |x: f64, _y: f64| Some(100.0 - (x - 5.0).abs());
    near_same(
        &crossings(&runs, "ft", Some(&z0), None),
        &pj(r#"[
         {"a":"ur1","b":"ur2","x":5,"y":0,"clear":0.30787401574802686,"flag":true,"levels":{"a":{"top":98.8,"bottom":98.30787401574803,"size":150},"b":{"top":98,"bottom":97.34383202099738,"size":200}}},
         {"a":"ur2","b":"ur1","x":5,"y":0,"clear":0.30787401574802686,"flag":true,"levels":{"a":{"top":98,"bottom":97.34383202099738,"size":200},"b":{"top":98.8,"bottom":98.30787401574803,"size":150}}}
        ]"#),
        1e-9,
        "crossings with the ground: both orders (ur1 crosses ur2, and ur2 the duplicate ur1), 0.31 ft of cover",
    );
    near_same(
        &crossings(&runs, "ft", None, None),
        &pj(r#"[
         {"a":"ur1","b":"ur2","x":5,"y":0,"clear":null,"flag":false,"levels":null},
         {"a":"ur2","b":"ur1","x":5,"y":0,"clear":null,"flag":false,"levels":null}
        ]"#),
        1e-9,
        "crossings without the ground",
    );
    let z100 = |_: f64, _: f64| Some(100.0);
    near_same(
        &crossings(&runs, "m", Some(&z100), Some(10.0))[0],
        &pj(
            r#"{"a":"ur1","b":"ur2","x":5,"y":0,"clear":0.6499999999999915,"flag":true,"levels":{"a":{"top":98.8,"bottom":98.64999999999999,"size":150},"b":{"top":98,"bottom":97.8,"size":200}}}"#,
        ),
        1e-9,
        "crossings in m with minClear 10: the cover 0.65 m is flagged",
    );
    let z2 = |_: f64, _: f64| Some(2.0);
    let pair = pj(
        r#"[{"id":"a","service":"water","pts":[{"x":0,"y":0},{"x":10,"y":0}],"size":100,"depth":1},{"id":"b","service":"sewer","pts":[{"x":5,"y":-5},{"x":5,"y":5}],"size":100,"depth":1}]"#,
    );
    near_same(
        &crossings(&pair, "ft", Some(&z2), None),
        &pj(
            r#"[{"a":"a","b":"b","x":5,"y":0,"clear":-0.32808398950131235,"flag":true,"levels":{"a":{"top":1,"bottom":0.6719160104986877,"size":100},"b":{"top":1,"bottom":0.6719160104986877,"size":100}}}]"#,
        ),
        1e-9,
        "a crossing of equal depths: clear is minus the pipe diameter (they touch)",
    );
    let line = pj(r#"[{"x":0,"y":2,"sta":0},{"x":10,"y":2,"sta":10},{"x":10,"y":-3,"sta":15}]"#);
    let z50 = |_: f64, _: f64| Some(50.0);
    near_same(
        &crossings_along(&line, &runs, "ft", Some(&z50)),
        &pj(r#"[
         {"sta":5,"run":"ur2","service":"sewer","name":"S","x":5,"y":2,"top":48,"bottom":47.343832020997375,"size":200,"depth":2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":48.8,"bottom":48.30787401574803,"size":150,"depth":1.2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":48.8,"bottom":48.30787401574803,"size":150,"depth":1.2}
        ]"#),
        1e-9,
        "crossingsAlong: sorted by station, both ur1 runs crossing the second leg",
    );
    near_same(
        &crossings_along(&line, &runs, "ft", None),
        &pj(r#"[
         {"sta":5,"run":"ur2","service":"sewer","name":"S","x":5,"y":2,"top":null,"bottom":null,"size":200,"depth":2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":null,"bottom":null,"size":150,"depth":1.2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":null,"bottom":null,"size":150,"depth":1.2}
        ]"#),
        1e-9,
        "crossingsAlong without the ground: no elevations",
    );
    near_same(
        &crossings_along(&line, &runs, "m", Some(&z50)),
        &pj(r#"[
         {"sta":5,"run":"ur2","service":"sewer","name":"S","x":5,"y":2,"top":48,"bottom":47.8,"size":200,"depth":2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":48.8,"bottom":48.65,"size":150,"depth":1.2},
         {"sta":12,"run":"ur1","service":"water","name":"W","x":10,"y":0,"top":48.8,"bottom":48.65,"size":150,"depth":1.2}
        ]"#),
        1e-9,
        "crossingsAlong in m",
    );
    // ---- trench
    near_same(
        &trench(&pj(r#"{"size":150,"depth":1.2,"pts":[{"x":0,"y":0},{"x":10,"y":0}]}"#), "ft", None, None, 0.5),
        &pj(
            r#"{"width":1.4921259842519685,"topWidth":3.684251968503937,"depthToInvert":2.1921259842519687,"area":5.6736363072726155,"length":10,"volume":56.73636307272616}"#,
        ),
        1e-9,
        "trench ft: the 150 mm pipe, 0.5 ft clearance, 1:2 sides",
    );
    near_same(
        &trench(&pj(r#"{"size":200,"depth":1.5,"pts":[{"x":0,"y":0},{"x":3,"y":4}]}"#), "m", Some(0.1), Some(0.2), 1.0),
        &pj(
            r#"{"width":0.6000000000000001,"topWidth":4.2,"depthToInvert":1.8,"area":4.320000000000001,"length":5,"volume":21.600000000000005}"#,
        ),
        1e-9,
        "trench m with a bedding and a 1:1 slope",
    );
    near_same(
        &trench(&pj(r#"{"depth":1,"pts":[{"x":0,"y":0},{"x":2,"y":0}]}"#), "ft", None, None, 0.5),
        &pj(
            r#"{"width":1.3280839895013123,"topWidth":3.1561679790026247,"depthToInvert":1.8280839895013123,"area":4.098794614255895,"length":2,"volume":8.19758922851179}"#,
        ),
        1e-9,
        "trench ft: the default size 100",
    );
    near_same(
        &trench(&pj(r#"{"size":300,"depth":1,"pts":[{"x":0,"y":0},{"x":2,"y":0}]}"#), "ft", None, None, 0.0),
        &pj(
            r#"{"width":1.984251968503937,"topWidth":1.984251968503937,"depthToInvert":2.484251968503937,"area":4.929381858763717,"length":2,"volume":9.858763717527435}"#,
        ),
        1e-9,
        "trench with vertical sides",
    );
    // ---- sceneItems
    let u = pj(U);
    near_same(
        &scene_items(&u, 1.0),
        &pj(r#"[
         {"layer":"U-WATR-RUN","kind":"poly","pts":[{"x":0,"y":0},{"x":10,"y":0}]},
         {"layer":"U-POWR-RUN","kind":"poly","pts":[{"x":0,"y":5},{"x":10,"y":5}]},
         {"layer":"U-WATR-NODE","kind":"poly","pts":[{"x":1.6,"y":2.6},{"x":4.4,"y":2.6},{"x":4.4,"y":5.4},{"x":1.6,"y":5.4}],"closed":true},
         {"layer":"U-WATR-NODE","kind":"text","x":5,"y":4,"rot":0,"mm":1.6,"align":"left","text":"H1"},
         {"layer":"U-SEWR-NODE","kind":"poly","pts":[{"x":5.6,"y":5.6},{"x":8.4,"y":5.6},{"x":8.4,"y":8.4},{"x":5.6,"y":8.4}],"closed":true},
         {"layer":"U-OSM-TEXT","kind":"text","x":0,"y":-4,"rot":0,"mm":1.8,"align":"left","text":"© OpenStreetMap contributors (ODbL)"}
        ]"#),
        1e-9,
        "sceneItems at 1 mm per unit: the runs, the node squares, one name, the attribution",
    );
    near_same(
        &scene_items(&u, 2.0)[2],
        &pj(
            r#"{"layer":"U-WATR-NODE","kind":"poly","pts":[{"x":2.3,"y":3.3},{"x":3.7,"y":3.3},{"x":3.7,"y":4.7},{"x":2.3,"y":4.7}],"closed":true}"#,
        ),
        1e-9,
        "sceneItems at 2 mm per unit: the node square is 1.4 mm in units",
    );
    near_same(
        &scene_items(&u, 2.0)[5],
        &pj(
            r#"{"layer":"U-OSM-TEXT","kind":"text","x":0,"y":-2,"rot":0,"mm":1.8,"align":"left","text":"© OpenStreetMap contributors (ODbL)"}"#,
        ),
        1e-9,
        "sceneItems at 2 mm per unit: the attribution 4 mm below",
    );
    let u_drawn = pj(
        r#"{ "runs":[{"id":"ur2","service":"power","pts":[{"x":0,"y":5},{"x":10,"y":5}],"size":0,"depth":1,"source":"drawn","name":"","material":"","owner":""}],"nodes":[{"id":"un2","service":"sewer","kind":"manhole","name":"","x":7,"y":7,"depth":3,"owner":"","source":"drawn"}],"osm":{"attribution":"© OpenStreetMap contributors (ODbL)","importedAt":"2026-01-01","count":2} }"#,
    );
    near_same(
        &scene_items(&u_drawn, 1.0),
        &pj(r#"[
         {"layer":"U-POWR-RUN","kind":"poly","pts":[{"x":0,"y":5},{"x":10,"y":5}]},
         {"layer":"U-SEWR-NODE","kind":"poly","pts":[{"x":5.6,"y":5.6},{"x":8.4,"y":5.6},{"x":8.4,"y":8.4},{"x":5.6,"y":8.4}],"closed":true}
        ]"#),
        1e-9,
        "nothing from osm: no attribution",
    );
    let mut u_osm_run = u.clone();
    u_osm_run["runs"] = json!([u["runs"][0].clone()]);
    assert_eq!(
        scene_items(&u_osm_run, 1.0).as_array().map(|a| a.len()),
        Some(5),
        "a run from osm with the osm block: the attribution is there"
    );
    let mut u_no_block = u_osm_run.clone();
    u_no_block.as_object_mut().map(|o| o.remove("osm"));
    assert_eq!(
        scene_items(&u_no_block, 1.0).as_array().map(|a| a.len()),
        Some(4),
        "no osm block: no attribution, though a run is from osm"
    );
    // ---- ifcModel
    let ifc1 = ifc_model(&u, "ft", Some(&z100));
    near_same(
        &ifc1["runs"],
        &pj(r#"[
         {"id":"ur1-1","run":"ur1","service":"water","cable":false,"name":"Main A","a":{"x":0,"y":0,"z":98.55393700787401},"b":{"x":10,"y":0,"z":98.55393700787401},"dia":0.49212598425196846,"material":"DI","owner":"City","depth":1.2,"osm":"way/1","source":"osm"},
         {"id":"ur2-1","run":"ur2","service":"power","cable":true,"name":"ur2","a":{"x":0,"y":5,"z":98.83595800524934},"b":{"x":10,"y":5,"z":98.83595800524934},"dia":0.32808398950131235,"material":"","owner":"","depth":1,"osm":"","source":"drawn"}
        ]"#),
        1e-9,
        "ifcModel ft: two runs, the cable flag, the pipe centres below the ground",
    );
    near_same(
        &ifc1["nodes"],
        &pj(r#"[
         {"id":"un1","service":"water","kind":"hydrant","name":"H1","x":3,"y":4,"z":98.5,"owner":"City","osm":"node/9","source":"osm"},
         {"id":"un2","service":"sewer","kind":"manhole","name":"un2","x":7,"y":7,"z":97,"owner":"","osm":"","source":"drawn"}
        ]"#),
        1e-9,
        "ifcModel: the two nodes at their depth, the id when the name is empty",
    );
    same(&ifc1["attribution"], &json!(ATTRIBUTION), "ifcModel: the attribution with an OSM block");
    near_same(
        &ifc_model(&u, "m", Some(&z100))["runs"][0],
        &pj(
            r#"{"id":"ur1-1","run":"ur1","service":"water","cable":false,"name":"Main A","a":{"x":0,"y":0,"z":98.725},"b":{"x":10,"y":0,"z":98.725},"dia":0.15,"material":"DI","owner":"City","depth":1.2,"osm":"way/1","source":"osm"}"#,
        ),
        1e-9,
        "ifcModel m: the diameter in metres",
    );
    assert_eq!(ifc_model(&u, "ft", None), Value::Null, "no ground: null");
    assert_eq!(ifc_model(&pj(r#"{"runs":[],"nodes":[]}"#), "ft", Some(&z100)), Value::Null, "nothing in the network: null");
    let z_gap = |x: f64, _y: f64| if x < 5.0 { Some(100.0) } else { None };
    let mut u_runs_only = u.clone();
    u_runs_only["nodes"] = json!([]);
    assert_eq!(ifc_model(&u_runs_only, "ft", Some(&z_gap)), Value::Null, "a run with a point without ground is left out entirely");
}
