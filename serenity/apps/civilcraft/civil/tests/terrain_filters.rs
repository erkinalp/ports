//! cc-civil's `terrain-filters.js` and `terrain-regions.js` against the values in the frozen 0.14.0 test
//! `tests/bin/test-civilcraft-cv.mjs` (section CV.6 tags and filters, minus the project-file part whose terrains are not
//! ported yet) and hand-worked region cases.

use cc_civil::i18n::{self, F};
use cc_civil::terrain_filters as tf;
use cc_civil::terrain_regions as tr;
use serde_json::{Value, json};

fn feature(id: &str, name: &str, tag: Option<&str>, x: f64, y: f64, z: f64) -> Value {
    let mut v = json!({ "id": id, "name": name, "pts": [{ "x": x, "y": y, "z": z }, { "x": x + 10.0, "y": y, "z": z + 1.0 }],
        "closed": false, "use": "off", "daylight": false, "cut": 2, "fill": 3 });
    if let Some(t) = tag.filter(|t| !t.is_empty()) {
        v["tag"] = json!(t);
    }
    v
}
fn features() -> Vec<Value> {
    vec![
        feature("f1", "Edge N", Some("Pond 1"), 10.0, 10.0, 100.0),
        feature("f2", "Edge S", Some("Pond 1"), 10.0, 30.0, 101.0),
        feature("f3", "Toe", Some("Pond 10"), 10.0, 50.0, 98.0),
        feature("f4", "Road CL", Some("Road"), 200.0, 200.0, 120.0),
        feature("f5", "Berm", Some(""), 12.0, 12.0, 105.0),
        feature("f6", "Lone pond", Some("pond 1"), 400.0, 400.0, 99.0),
    ]
}
fn m(o: Value) -> Value {
    tf::clean_match(Some(&o))
}
fn ids(m: &Value, feats: &[Value]) -> Vec<String> {
    tf::matching_ids(m, feats)
        .into_iter()
        .filter_map(|id| feats.iter().find(|f| f["id"] == json!(id)).and_then(|f| f["name"].as_str().map(str::to_string)))
        .collect()
}

#[test]
fn filters_match_lines() {
    let l = features();
    assert_eq!(ids(&m(json!({ "tag": "Pond 1" })), &l), vec!["Edge N", "Edge S", "Toe", "Lone pond"]);
    assert_eq!(ids(&m(json!({ "tag": "Pond 1", "tagExact": true })), &l), vec!["Edge N", "Edge S", "Lone pond"]);
    assert_eq!(ids(&m(json!({ "text": "edge" })), &l), vec!["Edge N", "Edge S"]);
    assert_eq!(ids(&m(json!({ "text": "Toe", "textExact": true })), &l), vec!["Toe"]);
    assert!(ids(&m(json!({ "text": "To", "textExact": true })), &l).is_empty());
    assert_eq!(ids(&m(json!({ "zMin": 100, "zMax": 102 })), &l), vec!["Edge N", "Edge S"]);
    assert_eq!(ids(&m(json!({ "zMax": 99.5 })), &l), vec!["Toe"]);
    assert_eq!(ids(&m(json!({ "zMin": 119 })), &l), vec!["Road CL"]);
    assert_eq!(
        ids(&m(json!({ "area": { "kind": "box", "x0": 0, "y0": 0, "x1": 50, "y1": 60 } })), &l),
        vec!["Edge N", "Edge S", "Toe", "Berm"]
    );
    assert_eq!(
        ids(&m(json!({ "area": { "kind": "box", "x1": 0, "y1": 0, "x0": 50, "y0": 60 } })), &l),
        vec!["Edge N", "Edge S", "Toe", "Berm"]
    );
    assert!(!ids(&m(json!({ "area": { "kind": "box", "x0": 11, "y0": 0, "x1": 50, "y1": 60 } })), &l).contains(&"Edge N".to_string()));
    let ring = json!({ "id": "f7", "name": "Site ring", "pts": [{ "x": 0, "y": 0 }, { "x": 60, "y": 0 }, { "x": 60, "y": 70 }, { "x": 0, "y": 70 }], "closed": true, "use": "off" });
    let mut all = l.clone();
    all.push(ring.clone());
    assert_eq!(ids(&m(json!({ "area": { "kind": "line", "id": "f7" } })), &all), vec!["Edge N", "Edge S", "Toe", "Berm"]);
    let open = json!({ "id": "f9001", "name": "Site ring", "pts": ring["pts"], "closed": false, "use": "off" });
    let mut all2 = l.clone();
    all2.push(open);
    assert!(ids(&m(json!({ "area": { "kind": "line", "id": "f9001" } })), &all2).is_empty());
    assert!(ids(&m(json!({ "area": { "kind": "line", "id": "f77" } })), &l).is_empty());
    assert_eq!(
        ids(&m(json!({ "tag": "pond", "text": "edge", "zMin": 100, "area": { "kind": "box", "x0": 0, "y0": 0, "x1": 50, "y1": 60 } })), &l),
        vec!["Edge N", "Edge S"]
    );
    assert!(ids(&m(json!({})), &l).is_empty());
    assert!(ids(&m(json!({ "tag": "   " })), &l).is_empty());
    let empty = m(json!({}));
    assert!(!tf::has_conditions(&empty));
    // untrusted match values are cleaned
    let bad = m(json!({ "zMin": "abc", "zMax": "", "tag": 5, "area": { "kind": "box", "x0": "a" } }));
    assert!(bad["zMin"].is_null() && bad["zMax"].is_null() && bad["tag"] == json!("") && bad["area"].is_null());
    let f = tf::clean_filter(Some(&json!({ "id": "x; drop", "name": "  Ponds ", "match": { "tag": "a" } }))).expect("filter");
    assert!(f["id"].is_null());
    assert_eq!(f["name"], json!("Ponds"));
    let f2 = tf::clean_filter(Some(&json!({ "id": "tf3", "name": "", "match": {} }))).expect("filter");
    assert_eq!(f2["name"], json!("Filter"));
    assert!(tf::clean_filter(Some(&json!(5))).is_none());
    // construction lines are never picked
    let mut c = feature("f8", "Edge N", Some("Pond 1"), 10.0, 10.0, 100.0);
    c["construction"] = json!(true);
    let mut l2 = l.clone();
    l2.push(c);
    assert_eq!(ids(&m(json!({ "tag": "Pond 1", "tagExact": true })), &l2), vec!["Edge N", "Edge S", "Lone pond"]);

    // objects
    let objs =
        vec![json!({ "kind": "pad", "id": "p1", "name": "House pad" }), json!({ "kind": "feature", "id": "f2", "name": "Pond edge" })];
    let mo = m(json!({ "object": { "kind": "pad", "name": "house" } }));
    assert_eq!(tf::matching_objects(&mo, &objs).len(), 1);
    let mi = m(json!({ "object": { "ids": ["feature:f2"] } }));
    assert_eq!(tf::matching_objects(&mi, &objs)[0]["id"], json!("f2"));
}

#[test]
fn filters_add_update_export_import() {
    let l = features();
    let mk_state = || {
        json!({
            "features": l,
            "terrains": [{ "id": "tn1", "name": "Pond", "on": true, "features": [], "points": [], "boundary": null, "holes": [] }],
            "terrainFilters": [
                { "id": "tf1", "name": "Pond 1", "match": m(json!({ "tag": "Pond 1", "tagExact": true })) },
                { "id": "tf2", "name": "Low", "match": m(json!({ "zMax": 99.5 })) }
            ]
        })
    };
    let mut st = mk_state();
    st["features"][0]["use"] = json!("eg");
    let r1 = tf::add_by_filters(&mut st, "tn1", &["tf1".into()], &[]);
    assert_eq!(r1["ok"], json!(true));
    assert_eq!(r1["added"].as_array().map(Vec::len), Some(3));
    assert_eq!(st["terrains"][0]["features"].as_array().map(Vec::len), Some(3));
    assert_eq!(st["terrains"][0]["filters"], json!(["tf1"]));
    assert_eq!(st["features"][0]["use"], json!("off"), "a line that was a breakline becomes drawn only");
    let r2 = tf::update_terrain(&mut st, "tn1", &[]);
    assert_eq!(r2["ok"], json!(true));
    assert_eq!(r2["added"].as_array().map(Vec::len), Some(0));
    assert_eq!(r2["matched"], json!(3));
    assert_eq!(st["terrains"][0]["features"].as_array().map(Vec::len), Some(3));
    // new matching line
    if let Some(a) = st["features"].as_array_mut() {
        a.push(feature("f10", "New edge", Some("Pond 1"), 20.0, 20.0, 100.0));
        a.push(feature("f11", "Other", Some("Road"), 20.0, 40.0, 100.0));
    }
    let r3 = tf::update_terrain(&mut st, "tn1", &[]);
    assert_eq!(r3["added"].as_array().map(Vec::len), Some(1));
    assert_eq!(st["terrains"][0]["features"].as_array().map(Vec::len), Some(4));
    assert_eq!(tf::update_terrain(&mut st, "tn1", &[])["added"].as_array().map(Vec::len), Some(0));
    // by hand first, then a filter
    let mut s2 = mk_state();
    if let Some(a) = s2["terrains"][0]["features"].as_array_mut() {
        a.push(json!("f1"));
    }
    let rr = tf::add_by_filters(&mut s2, "tn1", &["tf1".into()], &[]);
    assert_eq!(rr["added"].as_array().map(Vec::len), Some(2));
    assert_eq!(s2["terrains"][0]["features"].as_array().map(Vec::len), Some(3));
    // boundary and holes count as held
    let mut s3 = mk_state();
    s3["terrains"][0]["boundary"] = json!("f1");
    s3["terrains"][0]["holes"] = json!(["f2"]);
    assert_eq!(tf::add_by_filters(&mut s3, "tn1", &["tf1".into()], &[])["added"].as_array().map(Vec::len), Some(1));
    // two filters; the Toe matched by both once
    let mut s4 = mk_state();
    let r4 = tf::add_by_filters(&mut s4, "tn1", &["tf1".into(), "tf2".into()], &[]);
    assert_eq!(s4["terrains"][0]["features"].as_array().map(Vec::len), Some(4));
    assert_eq!(r4["perFilter"].as_array().map(Vec::len), Some(2));
    assert_eq!(s4["terrains"][0]["filters"], json!(["tf1", "tf2"]));
    assert_eq!(r4["perFilter"][1]["added"], json!(1));
    assert_eq!(tf::add_by_filters(&mut s4, "tn1", &["tf1".into(), "tf1".into()], &[])["perFilter"].as_array().map(Vec::len), Some(1));
    assert_eq!(tf::add_by_filters(&mut s4, "nope", &["tf1".into()], &[])["ok"], json!(false));
    assert_eq!(tf::add_by_filters(&mut s4, "tn1", &["tf99".into()], &[])["added"].as_array().map(Vec::len), Some(0));
    let mut s5 = mk_state();
    assert_eq!(tf::update_terrain(&mut s5, "tn1", &[])["added"].as_array().map(Vec::len), Some(0));
    // a deleted filter adds nothing
    if let Some(a) = s4["terrainFilters"].as_array_mut() {
        a.retain(|f| f["id"] != json!("tf2"));
    }
    if let Some(a) = s4["features"].as_array_mut() {
        a.push(feature("f12", "Deep", None, 1.0, 1.0, 90.0));
    }
    assert_eq!(tf::update_terrain(&mut s4, "tn1", &[])["added"].as_array().map(Vec::len), Some(0));
    // new members
    let tn = json!({ "features": ["f1"], "boundary": "f2", "holes": ["f3"] });
    assert_eq!(tf::new_members(&tn, &["f1".into(), "f2".into(), "f3".into(), "f4".into()]), vec!["f4"]);
    // export / import
    let txt = tf::export_filters(&[
        json!({ "id": "tf1", "name": "Pond 1", "match": m(json!({ "tag": "Pond 1", "area": { "kind": "box", "x0": 0, "y0": 0, "x1": 5, "y1": 5 } })) }),
        json!({ "id": "tf2", "name": "Ring", "match": m(json!({ "area": { "kind": "line", "id": "f5" }, "text": "x" })) }),
    ]);
    let tv: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    assert_eq!(tv["format"], json!("cadcraft-terrain-filters"));
    let imp = tf::import_filters(&txt, &["Pond 1".to_string()]);
    assert_eq!(imp["filters"].as_array().map(Vec::len), Some(2));
    assert_eq!(imp["filters"][0]["name"], json!("Pond 1 2"));
    assert_eq!(imp["filters"][1]["name"], json!("Ring"));
    assert!(imp["filters"].as_array().cloned().unwrap_or_default().iter().all(|f| f["id"].is_null()));
    assert_eq!(imp["filters"][0]["match"]["area"]["kind"], json!("box"));
    assert!(imp["filters"][1]["match"]["area"].is_null());
    assert!(imp["notes"].as_array().cloned().unwrap_or_default().iter().any(|n| n == &json!("area-line-dropped")));
    assert_eq!(tf::import_filters("nope", &[])["notes"][0], json!("not-json"));
    assert_eq!(tf::import_filters("{\"a\":1}", &[])["notes"][0], json!("not-filters"));
    assert_eq!(
        tf::import_filters("[{\"name\":\"bare list\",\"match\":{\"tag\":\"q\"}}]", &[])["filters"].as_array().map(Vec::len),
        Some(1)
    );
    let many: Vec<Value> = (0..500).map(|i| json!({ "name": format!("n{i}"), "match": { "tag": "t" } })).collect();
    let txt2 = json!({ "format": "cadcraft-terrain-filters", "filters": many }).to_string();
    assert_eq!(tf::import_filters(&txt2, &[])["filters"].as_array().map(Vec::len), Some(200));
    // describeMatch
    let none = tf::describe_match(&m(json!({})), &|v| v.to_string(), None);
    assert_eq!(none, i18n::t("tf.d.none", &[]));
    let two = tf::describe_match(&m(json!({ "tag": "a", "zMin": 1, "zMax": 2 })), &|v| v.to_string(), None);
    assert!(
        two.contains(&i18n::t("tf.d.tag", &[("v", F::from("a"))]))
            && two.contains(&i18n::t("tf.d.z.both", &[("a", F::from("1")), ("b", F::from("2"))])),
        "{two}"
    );
}

#[test]
fn terrain_regions_has_bounds_outlines_and_spans() {
    // shapes: old clip and new list
    let old = json!({ "clip": { "kind": "parcel", "id": "r1" } });
    let s = tr::tt_shapes(&old);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["clip"]["id"], json!("r1"));
    assert_eq!(s[0]["hole"], json!(false));
    let newv = json!({ "clip": { "kind": "parcel", "id": "r2" }, "shapes": [{ "clip": { "kind": "pad", "id": "p1" } }, { "clip": { "kind": "pad", "id": "p2" }, "hole": true }] });
    let s2 = tr::tt_shapes(&newv);
    assert_eq!(s2.len(), 2);
    assert_eq!(s2[1]["hole"], json!(true));
    assert!(tr::tt_shapes(&json!({})).is_empty());
    let cleaned =
        tr::clean_shapes(Some(&json!([{ "clip": { "a": 1 }, "hole": true }, 5, { "clip": 7 }])), |c| c.is_object().then(|| c.clone()));
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0]["hole"], json!(true));

    let poly = |pts: &[(f64, f64)]| -> Value { json!(pts.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect::<Vec<_>>()) };
    let square = poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    let hole = poly(&[(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)]);
    let reg = json!({ "ext": [square], "holes": [hole] });
    let r = tr::make_region(std::slice::from_ref(&reg), &[]);
    assert!(tr::region_has(Some(&r), 1.0, 1.0));
    assert!(!tr::region_has(Some(&r), 5.0, 5.0), "inside the hole");
    assert!(!tr::region_has(Some(&r), 20.0, 20.0));
    assert!(tr::region_has(None, 99.0, 99.0), "no region = the whole surface");
    let b = tr::region_bounds(Some(&r)).expect("bounds");
    assert_eq!(b, json!({ "minX": 0.0, "minY": 0.0, "maxX": 10.0, "maxY": 10.0 }));
    assert!(tr::region_bounds(None).is_none());
    let outlines = tr::region_outlines(Some(&r));
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[0]["hole"], json!(false));
    assert_eq!(outlines[1]["hole"], json!(true));
    // exception: an interior shape (exc ext is a hole outline; exc holes are exterior again)
    let r2 = tr::make_region(&[], &[reg]);
    assert!(!tr::region_has(Some(&r2), 1.0, 1.0));
    let o2 = tr::region_outlines(Some(&r2));
    assert_eq!(o2[0]["hole"], json!(true));
    assert_eq!(o2[1]["hole"], json!(false));
    // spans: whole [0,10] minus the region's spans
    let spans = tr::region_spans(Some(&r), vec![[0.0, 10.0]], &|polys| {
        if polys.is_empty() { vec![] } else { vec![[0.0, 10.0]] }
    });
    assert!(spans.is_empty(), "the exception spans the whole line");
    let empty_reg = json!({ "inc": [], "exc": [] });
    assert_eq!(tr::region_spans(Some(&empty_reg), vec![[0.0, 10.0]], &|_| vec![]), vec![[0.0, 10.0]]);
    // minus / merge through region_spans: two exterior spans merge
    let r3 = json!({ "inc": [{ "ext": [square], "holes": [] }], "exc": [] });
    let sp = tr::region_spans(Some(&r3), vec![[0.0, 10.0]], &|_| vec![[2.0, 4.0], [3.0, 6.0], [8.0, 8.0]]);
    assert_eq!(sp, vec![[2.0, 6.0]], "overlapping spans merge, tiny ones drop");
}
