//! Bid packages and leveling (`level.js`, 0.6 LC.13) with typed-quantity items: the packages by CSI division, their
//! costs and scope lines, the scope CSV, the bid edits (one undo step each, a bid left-out only its own package's
//! items), leveling with plugs and the low bid, clean_bids on a tampered list, awards and their cleanup.

use cc_takeoff::jv;
use cc_takeoff::level::*;
use cc_takeoff::model::{self, Takeoff};
use serde_json::{Value, json};

fn title(k: &str) -> String {
    if k.is_empty() { "No CSI number".to_string() } else { format!("Division {k}") }
}
fn add(t: &mut Takeoff, pairs: &[(&str, Value)]) -> String {
    let mut m = serde_json::Map::new();
    for (k, v) in pairs {
        m.insert((*k).to_string(), v.clone());
    }
    t.add_item(&m).unwrap_or(None).unwrap_or_default()
}
fn est(t: &Takeoff) -> Value {
    model::base_estimate(&t.state).to_json()
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

struct W {
    t: Takeoff,
    paint: String,
    slab: String,
}

fn takeoff() -> W {
    let mut t = Takeoff::default();
    let _board = add(
        &mut t,
        &[
            ("name", json!("Gypsum board")),
            ("type", json!("fixed")),
            ("unit", json!("SF")),
            ("qty", json!(1000)),
            ("mat", json!(15000)),
            ("lab", json!(20000)),
            ("csi", json!("09 21 16")),
        ],
    );
    let paint = add(
        &mut t,
        &[
            ("name", json!("Paint")),
            ("type", json!("fixed")),
            ("unit", json!("SF")),
            ("qty", json!(1000)),
            ("mat", json!(4000)),
            ("lab", json!(6000)),
            ("csi", json!("09 91 23")),
        ],
    );
    let _base = add(
        &mut t,
        &[
            ("name", json!("Base")),
            ("type", json!("fixed")),
            ("unit", json!("LF")),
            ("qty", json!(4)),
            ("mat", json!(10000)),
            ("csi", json!("09 65 13")),
        ],
    );
    let slab = add(
        &mut t,
        &[
            ("name", json!("Concrete slab")),
            ("type", json!("fixed")),
            ("unit", json!("CY")),
            ("qty", json!(20)),
            ("mat", json!(1500000)),
            ("lab", json!(500000)),
            ("csi", json!("03 30 00")),
        ],
    );
    let _mob = add(
        &mut t,
        &[("name", json!("Mobilization")), ("type", json!("fixed")), ("unit", json!("LS")), ("qty", json!(1)), ("mat", json!(20000000))],
    );
    W { t, paint, slab }
}

#[test]
fn packages_and_the_scope_csv() {
    let w = takeoff();
    let e = est(&w.t);
    let pk = bid_packages(&w.t.state, &e, Some(&title));
    assert_eq!(pk.len(), 3);
    let key_cost: Vec<String> =
        pk.iter().map(|p| format!("{}:{}", jv::str(p.get("key")).unwrap_or(""), jv::num(p.get("cost")).unwrap_or(0.0))).collect();
    assert_eq!(key_cost, vec!["03:400000", "09:450400", ":200000"]);
    let p09 = &pk[1];
    assert_eq!(p09["title"], json!("Division 09"));
    let names: Vec<&str> = p09["items"].as_array().map(|l| l.iter().filter_map(|x| x["name"].as_str()).collect()).unwrap_or_default();
    assert_eq!(names, vec!["Gypsum board", "Paint", "Base"]);
    let base = &p09["items"][2];
    assert!(jv::num(base.get("qty")) == Some(4.0) && base["unit"] == json!("LF") && jv::num(base.get("cost")) == Some(400.0));
    assert!(p09["sheets"].as_array().is_some_and(Vec::is_empty));
    let csv = package_csv(p09, None);
    let expected = "Scope: Division 09\r\nItem,CSI,Quantity,Unit,Sheets\r\nGypsum board,09 21 16,1000,SF,\r\nPaint,09 91 23,1000,SF,\r\nBase,09 65 13,4,LF,\r\n\r\nSheets,\r\n";
    assert_eq!(csv, expected);
    assert!(!csv.contains('$') && !csv.contains("1500"));
}

#[test]
fn bids_and_leveling() {
    let mut w = takeoff();
    let x = add_bid(&mut w.t, &json!({ "pkg": "09", "bidder": "Xavier Drywall", "amount": 420000 })).unwrap_or(None).unwrap_or_default();
    let y = add_bid(&mut w.t, &json!({ "pkg": "09", "bidder": "Yates Interiors", "amount": 360000, "excl": [w.paint, w.slab] }))
        .unwrap_or(None)
        .unwrap_or_default();
    let z = add_bid(&mut w.t, &json!({ "pkg": "09", "bidder": "Zed & Co", "amount": 440000, "note": "Valid 30 days" }))
        .unwrap_or(None)
        .unwrap_or_default();
    assert_eq!(w.t.state["bids"].as_array().map(Vec::len), Some(3));
    assert!(same(&w.t.state["bids"][1]["excl"], &json!([w.paint])), "a bid can only leave out items of its own package");
    let lv = leveling(&w.t.state, &est(&w.t), Some(&title));
    assert!(lv.len() == 1 && lv[0]["pkg"]["key"] == json!("09") && jv::num(lv[0].get("ours")) == Some(450400.0));
    let rows = lv[0]["bids"].as_array().cloned().unwrap_or_default();
    let by = |first: char| {
        rows.iter().find(|r| r["bid"]["bidder"].as_str().is_some_and(|s| s.starts_with(first))).cloned().unwrap_or(Value::Null)
    };
    assert!(jv::num(by('X').get("plug")) == Some(0.0) && jv::num(by('X').get("leveled")) == Some(420000.0));
    assert!(jv::num(by('Y').get("plug")) == Some(100000.0) && jv::num(by('Y').get("leveled")) == Some(460000.0));
    assert_eq!(jv::num(by('Z').get("leveled")), Some(440000.0));
    assert_eq!(lv[0]["low"], json!(x));
    assert!(jv::num(by('X').get("diff")) == Some(-30400.0) && jv::num(by('Y').get("diff")) == Some(9600.0));
    // Y confirms paint is in: now the low bid; one undo puts the left-out paint back
    assert!(update_bid(&mut w.t, &y, &json!({ "excl": [] }), None).unwrap_or(false));
    let lv2 = leveling(&w.t.state, &est(&w.t), Some(&title));
    assert!(lv2[0]["low"] == json!(y) && jv::num(lv2[0]["bids"][1].get("leveled")) == Some(360000.0));
    w.t.undo();
    assert!(same(&w.t.state["bids"][1]["excl"], &json!([w.paint])));
    // a negative amount becomes 0; undo
    assert!(update_bid(&mut w.t, &z, &json!({ "amount": -5 }), None).unwrap_or(false));
    assert_eq!(jv::num(w.t.state["bids"][2].get("amount")), Some(0.0));
    w.t.undo();
    assert_eq!(jv::num(w.t.state["bids"][2].get("amount")), Some(440000.0));
    // a tampered list: bad package, no bidder, repeated id dropped; a fractional amount → 0; other-package items left out
    let mut list = w.t.state["bids"].as_array().cloned().unwrap_or_default();
    list.push(json!({ "id": "v900", "pkg": "9", "bidder": "x", "amount": 1 }));
    list.push(json!({ "id": "v901", "pkg": "09", "bidder": "", "amount": 1 }));
    list.push(json!({ "id": "v902", "pkg": "09", "bidder": "Q", "amount": 1.5, "excl": ["nope", w.slab] }));
    list.push(json!({ "id": w.t.state["bids"][0]["id"], "pkg": "09", "bidder": "dup", "amount": 1 }));
    let items = w.t.state["items"].as_array().cloned().unwrap_or_default();
    let clean = clean_bids(&Value::Array(list), &items);
    assert_eq!(clean.len(), 4);
    assert_eq!(jv::num(clean[3].get("amount")), Some(0.0));
    assert!(clean[3]["excl"].as_array().is_some_and(Vec::is_empty));
    // awards
    let bad = set_award(&mut w.t, "09", Some(&w.slab), None);
    assert!(!bad.unwrap_or(true), "a bid of another package cannot be awarded");
    assert!(set_award(&mut w.t, "09", Some(&x), None).unwrap_or(false));
    assert_eq!(w.t.state["awards"][0]["bid"], json!(x));
    assert!(remove_bid(&mut w.t, &x).unwrap_or(false));
    assert!(w.t.state.get("awards").is_none(), "no award without its bid");
    let awards = clean_awards(
        &json!([{ "pkg": "09", "bid": y }, { "pkg": "09", "bid": w.slab }, { "pkg": "09", "bid": "nope" }]),
        &w.t.state["bids"].as_array().cloned().unwrap_or_default(),
    );
    assert!(same(&Value::Array(awards), &json!([{ "pkg": "09", "bid": y }])));
}

#[test]
fn the_chosen_bid_in_the_estimate() {
    let mut w = takeoff();
    let e = est(&w.t);
    assert_eq!(jv::num(e.get("total")), Some(1050400.0));
    assert!(same(&apply_awards(&w.t.state, &e), &e), "without awards the estimate is itself");
    let x = add_bid(&mut w.t, &json!({ "pkg": "09", "bidder": "Xavier Drywall", "amount": 420000 })).unwrap_or(None).unwrap_or_default();
    let y = add_bid(&mut w.t, &json!({ "pkg": "09", "bidder": "Yates Interiors", "amount": 360000, "excl": [w.paint] }))
        .unwrap_or(None)
        .unwrap_or_default();
    set_award(&mut w.t, "09", Some(&x), None).unwrap_or(false);
    let e = est(&w.t);
    let ax = apply_awards(&w.t.state, &e);
    let rows = ax["rows"].as_array().cloned().unwrap_or_default();
    let item_id = |i: usize| w.t.state["items"][i]["id"].as_str().unwrap_or("").to_string();
    let row_of = |id: &str| rows.iter().find(|r| r["itemId"] == json!(id)).cloned().unwrap_or(Value::Null);
    let board = row_of(&item_id(0));
    assert_eq!(jv::num(board.get("total")), Some(0.0));
    assert_eq!(jv::num(board.get("matExt")), Some(0.0));
    assert_eq!(board["awarded"], json!("Xavier Drywall"));
    assert_eq!(jv::num(board.get("ownTotal")), Some(350000.0));
    assert_eq!(jv::num(row_of(&item_id(3)).get("total")), Some(400000.0), "another package keeps its pricing");
    let sub = rows.iter().find(|r| r["kind"] == json!("subcontract")).cloned().unwrap_or(Value::Null);
    assert_eq!(sub["pkg"], json!("09"));
    assert_eq!(sub["bidId"], json!(x));
    assert_eq!(sub["bidder"], json!("Xavier Drywall"));
    assert_eq!(jv::num(sub.get("subExt")), Some(420000.0));
    assert!(
        jv::num(ax.get("matTotal")) == Some(500000.0)
            && jv::num(ax.get("labTotal")) == Some(100000.0)
            && jv::num(ax.get("subTotal")) == Some(420000.0)
    );
    assert_eq!(jv::num(ax.get("total")), Some(1020000.0));
    // a bid that leaves paint out: paint stays at our own cost, board and base drop out
    set_award(&mut w.t, "09", Some(&y), None).unwrap_or(false);
    let e = est(&w.t);
    let ay = apply_awards(&w.t.state, &e);
    let rows2 = ay["rows"].as_array().cloned().unwrap_or_default();
    let paint_row = rows2.iter().find(|r| r["name"] == json!("Paint")).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(paint_row.get("total")), Some(100000.0));
    assert!(paint_row.get("awarded").is_none());
    let b2 = rows2.iter().find(|r| r["name"] == json!("Gypsum board")).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(b2.get("total")), Some(0.0));
    assert!(
        jv::num(ay.get("matTotal")) == Some(540000.0)
            && jv::num(ay.get("labTotal")) == Some(160000.0)
            && jv::num(ay.get("subTotal")) == Some(360000.0)
    );
    assert_eq!(jv::num(ay.get("total")), Some(1060000.0));
    assert_eq!(jv::num(ay.get("days")), jv::num(e.get("days")));
}
