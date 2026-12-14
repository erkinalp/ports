//! Typed quantities (0.6 TK.5+): the `fixed` item type — its own quantity in its unit, no marks, a bid area and an
//! origin; the estimate's item row at that quantity (with waste); vars {Q}; the guards (no mark on it, no fixed on an
//! item with marks) and the area cleanup.

use cc_takeoff::jv;
use cc_takeoff::model::*;
use serde_json::{Map, Value, json};

fn obj(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_string(), v.clone());
    }
    m
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

#[test]
fn a_typed_quantity_item() {
    let mut t = Takeoff::default();
    let id = t
        .add_item(&obj(&[
            ("name", json!("Cut")),
            ("type", json!("fixed")),
            ("unit", json!("CY")),
            ("qty", json!(1234.5)),
            ("waste", json!(1000)),
            ("mat", json!(123456)),
            ("lab", json!(40000)),
        ]))
        .unwrap()
        .unwrap();
    let it = t.item(&id).cloned().unwrap_or(Value::Null);
    assert!(same(
        &it,
        &json!({ "id": id, "name": "Cut", "type": "fixed", "color": "#D62728", "unit": "CY", "heightFt": 0,
                 "waste": 1000, "mat": 123456, "lab": 40000, "components": [], "qty": 1234.5 })
    ));
    assert!(kinds_of(Some(&it)).is_empty(), "a typed quantity has no kinds of mark");
    assert_eq!(vars_of("fixed"), &["Q"]);
    // the estimate at its own quantity
    let est = estimate_all(&t.state);
    let row = est.rows.iter().find(|r| r["itemId"] == json!(id.as_str())).cloned().unwrap_or(Value::Null);
    assert_eq!(row["kind"], json!("item"));
    assert_eq!(row["type"], json!("fixed"));
    assert_eq!(row["qty"], json!(1234.5));
    assert_eq!(row["unit"], json!("CY"));
    let qw = jv::num(row.get("qtyW")).unwrap_or(0.0);
    assert!((qw - 1357.95).abs() < 1e-9, "qty with 10% waste: 1,357.95 CY");
    assert_eq!(jv::num(row.get("matExt")), Some(1676471.0));
    assert_eq!(jv::num(row.get("labExt")), Some(543180.0));
    assert_eq!(jv::num(row.get("total")), Some(2219651.0));
    // a bad unit falls to the fixed default (LS), a negative quantity becomes 0
    let m0 = t
        .add_item(&obj(&[("name", json!("Mob")), ("type", json!("fixed")), ("unit", json!("bogus")), ("qty", json!(1))]))
        .unwrap()
        .unwrap();
    assert_eq!(t.item(&m0).unwrap()["unit"], json!("LS"));
    t.update_item(&m0, &obj(&[("qty", json!(-5))]), None).unwrap();
    assert_eq!(jv::num(t.item(&m0).unwrap().get("qty")), Some(0.0));
    t.update_item(&m0, &obj(&[("qty", json!(1.5))]), None).unwrap();
    assert_eq!(t.item(&m0).unwrap()["qty"], json!(1.5));
}

#[test]
fn marks_and_the_type_guard() {
    let mut t = Takeoff::default();
    let cut =
        t.add_item(&obj(&[("name", json!("Cut")), ("type", json!("fixed")), ("unit", json!("CY")), ("qty", json!(10))])).unwrap().unwrap();
    let mark = obj(&[("item", json!(cut)), ("sheet", json!("p:0")), ("pts", json!([[0, 0]]))]);
    assert!(t.add_mark(&mark).is_err(), "a mark on a typed quantity is refused");
    let run = t.add_item(&obj(&[("name", json!("Run")), ("type", json!("linear"))])).unwrap().unwrap();
    let m2 = obj(&[("item", json!(run)), ("sheet", json!("p:0")), ("pts", json!([[0, 0], [72, 0]]))]);
    t.add_mark(&m2).unwrap();
    let r = t.update_item(&run, &obj(&[("type", json!("fixed")), ("unit", json!("LS")), ("qty", json!(1))]), None);
    assert!(r.is_err(), "an item with marks can't become a typed quantity");
    assert_eq!(t.item(&run).unwrap()["type"], json!("linear"));
    // a typed quantity takes no second conditions
    let before = t.item(&cut).cloned().unwrap_or(Value::Null);
    let _ = t.set_cond(&cut, "count", true);
    assert!(t.item(&cut).unwrap().get("conds").is_none());
    let _ = before;
}

#[test]
fn areas_and_origin() {
    let mut t = Takeoff::default();
    let cut =
        t.add_item(&obj(&[("name", json!("Cut")), ("type", json!("fixed")), ("unit", json!("CY")), ("qty", json!(10))])).unwrap().unwrap();
    let b1 = t.add_area(Some(&json!("Phase 1"))).unwrap().unwrap();
    t.update_item(&cut, &obj(&[("area", json!(b1))]), None).unwrap();
    assert_eq!(t.item(&cut).unwrap()["area"], json!(b1));
    let mob =
        t.add_item(&obj(&[("name", json!("Mob")), ("type", json!("fixed")), ("unit", json!("LS")), ("qty", json!(1))])).unwrap().unwrap();
    t.update_item(&mob, &obj(&[("area", json!("nope"))]), None).unwrap();
    assert!(t.item(&mob).unwrap().get("area").is_none(), "a bid area that doesn't exist is never kept");
    t.remove_area(&b1).unwrap();
    assert!(t.item(&cut).unwrap().get("area").is_none(), "removing a bid area leaves its typed quantity in none");

    let o =
        clean_origin(Some(&json!({ "app": "CivilCraft", "project": "North lot", "key": "earthwork:cut", "at": "2026-10-18T12:00:00Z" })))
            .unwrap();
    assert!(same(&o, &json!({ "app": "CivilCraft", "project": "North lot", "key": "earthwork:cut", "at": "2026-10-18T12:00:00Z" })));
    assert!(clean_origin(Some(&json!({ "key": "bad key" }))).is_none());
    assert!(clean_origin(Some(&json!({ "key": "k", "at": "yesterday" }))).is_some_and(|x| x.get("at").is_none()));
    let origin = o.clone();
    let imp = t
        .add_item(&obj(&[
            ("name", json!("Fill")),
            ("type", json!("fixed")),
            ("unit", json!("CY")),
            ("qty", json!(42.72)),
            ("origin", origin.clone()),
        ]))
        .unwrap()
        .unwrap();
    assert!(same(t.item(&imp).unwrap().get("origin").unwrap_or(&Value::Null), &origin));
    let est = estimate_all(&t.state);
    let row = est.rows.iter().find(|r| r["itemId"] == json!(imp.as_str())).cloned().unwrap_or(Value::Null);
    assert!(same(row.get("origin").unwrap_or(&Value::Null), &origin), "the origin travels onto the estimate row");
    // saving and reading back keeps the typed quantity
    let back = read_project(&t.to_json("2026-12-15T00:00:00Z")).map(|r| r.state).unwrap_or(Value::Null);
    let it = jv::arr(back.get("items")).and_then(|l| l.iter().find(|x| x["id"] == json!(imp.as_str()))).cloned().unwrap_or(Value::Null);
    assert!(same(&it, t.item(&imp).unwrap_or(&Value::Null)));
}

#[test]
fn given_counts_and_the_area_filter() {
    let mut t = Takeoff::default();
    let g = t
        .add_item(&obj(&[
            ("name", json!("Outlets")),
            ("type", json!("count")),
            ("unit", json!("EA")),
            ("given", json!(5)),
            ("origin", json!({ "app": "BimCraft", "project": "Tower", "key": "elec:outlets", "at": "2026-10-18T12:00:00Z" })),
        ]))
        .unwrap()
        .unwrap();
    assert_eq!(jv::num(t.item(&g).unwrap().get("given")), Some(5.0));
    let est = estimate_all(&t.state);
    let row = est.rows.iter().find(|r| r["itemId"] == json!(g.as_str())).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(row.get("qty")), Some(5.0));
    assert_eq!(jv::num(row.get("given")), Some(5.0));
    assert_eq!(row["origin"]["app"], json!("BimCraft"));
    assert_eq!(jv::num(row.get("marks")), Some(0.0));
    // a fractional given is not kept; an update to a whole number is
    let c = t
        .add_item(&obj(&[("name", json!("Doors")), ("type", json!("count")), ("unit", json!("EA")), ("given", json!(2.5))]))
        .unwrap()
        .unwrap();
    assert!(t.item(&c).unwrap().get("given").is_none());
    t.update_item(&c, &obj(&[("given", json!(7))]), None).unwrap();
    assert_eq!(jv::num(t.item(&c).unwrap().get("given")), Some(7.0));

    // typed quantities in bid areas: q.fixed follows the area / exclude filter
    let b1 = t.add_area(Some(&json!("Phase 1"))).unwrap().unwrap();
    let cut = t
        .add_item(&obj(&[
            ("name", json!("Cut")),
            ("type", json!("fixed")),
            ("unit", json!("CY")),
            ("qty", json!(100)),
            ("area", json!(b1)),
        ]))
        .unwrap()
        .unwrap();
    let other = t
        .add_item(&obj(&[("name", json!("Other")), ("type", json!("fixed")), ("unit", json!("CY")), ("qty", json!(50))]))
        .unwrap()
        .unwrap();
    let q = quantities(&t.state, &QOpts::default());
    assert_eq!(q.get(&cut).and_then(|x| x.fixed), Some(100.0));
    assert_eq!(q.get(&other).and_then(|x| x.fixed), Some(50.0));
    let qn = quantities(&t.state, &QOpts { area: Some(None), exclude: None });
    assert_eq!(qn.get(&cut).and_then(|x| x.fixed), Some(0.0), "a typed quantity in Phase 1 is out of the marks in no bid area");
    assert_eq!(qn.get(&other).and_then(|x| x.fixed), Some(50.0));
    let qa = quantities(&t.state, &QOpts { area: Some(Some(b1.clone())), exclude: None });
    assert_eq!(qa.get(&cut).and_then(|x| x.fixed), Some(100.0));
    assert_eq!(qa.get(&other).and_then(|x| x.fixed), Some(0.0));
    let mut ex = std::collections::HashSet::new();
    ex.insert(b1.clone());
    let qe = quantities(&t.state, &QOpts { area: None, exclude: Some(ex) });
    assert_eq!(qe.get(&cut).and_then(|x| x.fixed), Some(0.0), "an add alternate's typed quantity is out of the base bid");
    let est_area = estimate(&t.state, &qa);
    let r_cut = est_area.rows.iter().find(|r| r["itemId"] == json!(cut.as_str())).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(r_cut.get("qty")), Some(100.0));
    let est_none = estimate(&t.state, &qn);
    let r_cut2 = est_none.rows.iter().find(|r| r["itemId"] == json!(cut.as_str())).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(r_cut2.get("qty")), Some(0.0), "a filtered typed quantity prices at zero");
    // given counts are dropped when a bid area filter is on
    let qg = quantities(&t.state, &QOpts { area: Some(None), exclude: None });
    assert_eq!(qg.get(&g).map(|x| x.tot.count), Some(0.0));
}
