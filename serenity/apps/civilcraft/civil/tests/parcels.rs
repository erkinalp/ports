//! parcels.js (0.16.0) against the 0.16.0 JS module run under Node (`fixtures/parcels/oracle.json` holds the
//! oracle's output): the right of way along an alignment (straight, circular, spiral, angle point, refusals),
//! lot numbers / renumbering, corner and side editing, joined parcels (outline, members, member lines, labels)
//! and the parcel clean-up of styles / element styles / members.

use cc_civil::alignment::{Pi, build_alignment};
use cc_civil::geo::P2;
use cc_civil::js::J;
use cc_civil::parcels::*;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/parcels/oracle.json")).expect("oracle fixture")
}

/// JSON equality ignoring object key order, numbers within a relative tolerance.
fn same(got: &Value, want: &Value, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            let tol = 1e-7 * y.abs().max(1.0);
            assert!((x - y).abs() <= tol, "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                same(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<&String> = a.keys().collect();
            let mut kb: Vec<&String> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                same(v, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

fn corners(v: &Value, key: &str) -> Vec<Corner> {
    read_corners(v.get(key))
}

fn p2(v: &Value) -> P2 {
    P2 { x: v["x"].as_f64().unwrap_or(f64::NAN), y: v["y"].as_f64().unwrap_or(f64::NAN) }
}

fn from_raw(v: &Value) -> Vec<Parcel> {
    v.as_array().map(|a| a.iter().filter_map(clean_parcel).collect()).unwrap_or_default()
}

fn read_opts(o: &Value) -> RenumberOpts {
    RenumberOpts {
        ids: o.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()),
        prefix: o.get("prefix").and_then(Value::as_str).unwrap_or("").to_string(),
        first: o.get("first").and_then(Value::as_f64).unwrap_or(1.0),
        step: o.get("step").and_then(Value::as_f64).unwrap_or(1.0),
        order: o.get("order").and_then(Value::as_str).unwrap_or("list").to_string(),
        a: o.get("a").filter(|x| x.is_object()).map(p2),
        b: o.get("b").filter(|x| x.is_object()).map(p2),
    }
}

#[test]
fn right_of_way_matches_the_node_oracle() {
    let f = fixture();
    let specs = f["rowAl"].as_object().expect("rowAl");
    let mut built: std::collections::HashMap<String, cc_civil::alignment::Alignment> = std::collections::HashMap::new();
    for (name, spec) in specs {
        let pis: Vec<Pi> = spec["pis"].as_array().map(|a| a.iter().map(cc_civil::alignment::read_pi).collect()).unwrap_or_default();
        let al = build_alignment(&pis, spec["start"].as_f64().unwrap_or(0.0));
        assert!(al.ok(), "alignment {name}: {:?}", al.errors);
        built.insert(name.clone(), al);
    }
    let rows = f["row"].as_array().expect("row");
    for row in rows {
        let name = row["name"].as_str().unwrap_or("");
        let al = built.get(row["al"].as_str().unwrap_or("")).expect("alignment");
        let o = &row["opts"];
        let left = o["left"].as_f64().unwrap_or(f64::NAN);
        let right = o["right"].as_f64().unwrap_or(f64::NAN);
        let sta0 = o.get("sta0").and_then(Value::as_f64);
        let sta1 = o.get("sta1").and_then(Value::as_f64);
        let tol = o.get("tol").and_then(Value::as_f64).unwrap_or(ROW_TOL);
        let got = right_of_way(al, left, right, sta0, sta1, tol);
        same(&got, &row["expect"], name);
    }
    // a few readings the JS test states by hand
    let al = built.get("basic").expect("basic");
    let r = right_of_way(al, 10.0, 10.0, None, None, ROW_TOL);
    assert_eq!(r["ok"], json!(true));
    assert!((r["area"].as_f64().unwrap_or(0.0) - 20.0 * al.length).abs() < 1e-6, "area = 20 x the length");
    let radii: Vec<i64> = courses(&read_corners(r.get("pts")))
        .iter()
        .filter_map(|c| match c {
            Course::Curve { a, .. } => Some(a.r.round() as i64),
            Course::Line { .. } => None,
        })
        .collect();
    let mut sorted = radii.clone();
    sorted.sort();
    assert_eq!(sorted, vec![190, 210], "the curves are R 190 and R 210");
    let r = right_of_way(al, 250.0, 10.0, None, None, ROW_TOL);
    assert_eq!(r["code"], json!("radius"));
    assert_eq!(r["side"], json!("left"));
    assert_eq!(r["radius"], json!(200.0));
}

#[test]
fn lot_numbers_and_renumbering_match_the_node_oracle() {
    let f = fixture();
    let lot = &f["lot"];
    let parcels = from_raw(&lot["parcels"]);
    for c in lot["splitNumber"].as_array().expect("splitNumber") {
        let got = split_number(c["name"].as_str().unwrap_or("")).map(|s| s.j()).unwrap_or(Value::Null);
        same(&got, &c["expect"], "splitNumber");
    }
    for c in lot["lotLabel"].as_array().expect("lotLabel") {
        let got = lot_label(c["prefix"].as_str().unwrap_or(""), c["n"].as_f64().unwrap_or(0.0), c["width"].as_u64().unwrap_or(0) as usize);
        same(&json!(got), &c["expect"], "lotLabel");
    }
    for c in lot["prefixInUse"].as_array().expect("prefixInUse") {
        let ps = from_raw(&c["parcels"]);
        let got = prefix_in_use(&ps, c["fallback"].as_str().unwrap_or(""), c.get("prefer").and_then(Value::as_str));
        same(&json!(got), &c["expect"], "prefixInUse");
    }
    for c in lot["namesAfter"].as_array().expect("namesAfter") {
        let ps = from_raw(&c["parcels"]);
        let got = names_after(&ps, c["prefix"].as_str().unwrap_or(""), c["count"].as_u64().unwrap_or(0) as usize);
        same(&json!(got), &c["expect"], "namesAfter");
    }
    for c in lot["nextNames"].as_array().expect("nextNames") {
        let ps = from_raw(&c["parcels"]);
        let got = next_names(
            &ps,
            c["count"].as_u64().unwrap_or(0) as usize,
            c["fallback"].as_str().unwrap_or(""),
            c.get("prefer").and_then(Value::as_str),
        );
        same(&json!(got), &c["expect"], "nextNames");
    }
    for c in lot["renumberPlan"].as_array().expect("renumberPlan") {
        let ps = from_raw(&c["parcels"]);
        let opts = read_opts(&c["opts"]);
        let got = renumber_plan(&ps, &opts).j();
        same(&got, &c["expect"], "renumberPlan");
    }
    // the hand readings of the JS test
    let lr = renumber_plan(&parcels, &RenumberOpts { prefix: "Lot".into(), first: 101.0, order: "lr".into(), ..RenumberOpts::list() });
    let names: Vec<String> = lr.iter().map(|x| format!("{} {}", x.id.clone().unwrap_or_default(), x.name)).collect();
    assert_eq!(names.join(","), "r2 Lot 101,r4 Lot 102,r3 Lot 103,r1 Lot 104", "left to right");
}

#[test]
fn corners_sides_and_measures_match_the_node_oracle() {
    let f = fixture();
    let c = &f["corners"];
    for t in c["addCorner"].as_array().expect("addCorner") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = add_corner(&parcel, t["side"].as_i64().unwrap_or(-1), &t["at"]);
        same(&got, &t["expect"], "addCorner");
    }
    for t in c["removeCorner"].as_array().expect("removeCorner") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = remove_corner(&parcel, t["i"].as_i64().unwrap_or(-1));
        same(&got, &t["expect"], "removeCorner");
    }
    for t in c["removeSide"].as_array().expect("removeSide") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = remove_side(&parcel, t["side"].as_i64().unwrap_or(-1));
        same(&got, &t["expect"], "removeSide");
    }
    for t in c["nearestSide"].as_array().expect("nearestSide") {
        let pts = read_corners(t.get("pts"));
        let p = p2(&t["p"]);
        let got = nearest_side(&pts, &p).unwrap_or(Value::Null);
        same(&got, &t["expect"], "nearestSide");
    }
    for t in c["nearestCorner"].as_array().expect("nearestCorner") {
        let pts = read_corners(t.get("pts"));
        let p = p2(&t["p"]);
        let got = nearest_corner(&pts, &p).unwrap_or(Value::Null);
        same(&got, &t["expect"], "nearestCorner");
    }
    for t in c["flattenOutline"].as_array().expect("flattenOutline") {
        let pts = read_corners(t.get("pts"));
        let got = flatten_outline(&pts, t["sag"].as_f64().unwrap_or(0.01)).j();
        same(&got, &t["expect"], "flattenOutline");
    }
    for t in c["signedParcelArea"].as_array().expect("signedParcelArea") {
        let pts = read_corners(t.get("pts"));
        same(&json!(signed_parcel_area(&pts)), &t["expect"], "signedParcelArea");
    }
    for t in c["labelLength"].as_array().expect("labelLength") {
        let got = label_length(t["v"].as_f64().unwrap_or(0.0), t["units"].as_str().unwrap_or("ft"));
        same(&json!(got), &t["expect"], "labelLength");
    }
    // the JS test's readings by hand
    let r = cc_civil::parcels::read_parcel(&c["rect"]);
    let got = add_corner(&r, 0, &json!({ "x": 20, "y": 0.001 }));
    let p = cc_civil::parcels::read_parcel(&got["parcel"]);
    assert_eq!(p.pts.len(), 5, "add a corner: five corners");
    assert!((parcel_area(&p.pts) - 1200.0).abs() < 1e-6, "area 1,200");
    assert_eq!(r.pts.len(), 4, "the parcel given is not changed");
}

#[test]
fn joined_parcels_match_the_node_oracle() {
    let f = fixture();
    let j = &f["joined"];
    for t in j["joinParcels"].as_array().expect("joinParcels") {
        let list = t["list"].as_array().cloned().unwrap_or_default();
        let got = join_parcels(&list);
        same(&got, &t["expect"], "joinParcels");
    }
    for t in j["takeApart"].as_array().expect("takeApart") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = take_apart(&parcel);
        same(&got, &t["expect"], "takeApart");
    }
    for t in j["memberLines"].as_array().expect("memberLines") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = member_lines(&parcel).j();
        same(&got, &t["expect"], "memberLines");
    }
    for t in j["labels"].as_array().expect("labels") {
        let parcel = cc_civil::parcels::read_parcel(&t["parcel"]);
        let got = Value::Array(parcel_labels(&parcel, t["units"].as_str().unwrap_or("ft"), t["unitPerMm"].as_f64().unwrap_or(1.0)));
        same(&got, &t["expect"], "labels");
    }
    for t in j["clean"].as_array().expect("clean") {
        let got = clean_parcel(&t["obj"]).map(|p| p.j()).unwrap_or(Value::Null);
        same(&got, &t["expect"], "clean");
    }
    // the JS test's readings by hand: a joined parcel's members survive a save and a read
    let joined = clean_parcel(&j["clean"][0]["obj"]).expect("joined");
    assert_eq!(joined.members.as_ref().map(Vec::len), Some(2));
    let back = clean_parcel(&joined.j()).expect("read back");
    assert_eq!(back.j(), joined.j(), "a joined parcel survives a save and a read");
}
