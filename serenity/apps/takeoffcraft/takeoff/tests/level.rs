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

fn item_id(w: &W, i: usize) -> String {
    w.t.state["items"][i]["id"].as_str().unwrap_or("").to_string()
}

#[test]
fn website_requests_and_reviews() {
    let mut w = takeoff();
    let uuid_a = "aaaaaaaa-0000-4000-8000-000000000001";
    let uuid_b = "bbbbbbbb-0000-4000-8000-000000000002";
    let req = |opens: &str, n: i64| {
        json!({ "uuid": uuid_a, "pkg": "09", "title": "Library: 09", "at": "2026-10-23T12:00:00.000Z",
                "due": "2026-11-02T22:00:00.000Z", "opens": opens, "n": n })
    };
    let u0 = w.t.undo_stack.len();
    assert!(add_request(&mut w.t, &req("2026-11-02T23:00:00.000Z", 2)).unwrap_or(false));
    assert!(add_request(&mut w.t, &req("", 3)).unwrap_or(false));
    assert_eq!(w.t.state["bidreqs"].as_array().map(Vec::len), Some(1));
    assert_eq!(jv::num(w.t.state["bidreqs"][0].get("n")), Some(3.0));
    assert_eq!(w.t.state["bidreqs"][0]["opens"], json!(""));
    assert_eq!(w.t.undo_stack.len(), u0 + 2);
    let reqs = clean_requests(&json!([
        { "uuid": uuid_a, "pkg": "09", "title": "Library: 09", "at": "2026-10-23T12:00:00.000Z", "due": "2026-11-02T22:00:00.000Z", "opens": "2026-11-02T23:00:00.000Z", "n": 2 },
        { "uuid": "nope", "pkg": "09" }, { "uuid": uuid_b, "pkg": "x" }, { "uuid": uuid_a, "pkg": "09", "n": 9 }, null,
        { "uuid": uuid_b, "pkg": "", "title": "T\u{0}\u{1}", "n": -4, "due": "soon" }
    ]));
    assert_eq!(reqs.len(), 2);
    assert!(
        reqs[1]["uuid"] == json!(uuid_b)
            && reqs[1]["pkg"] == json!("")
            && jv::num(reqs[1].get("n")) == Some(0.0)
            && reqs[1]["due"] == json!("")
            && reqs[1]["title"] == json!("T")
    );

    // prices come back
    let ra = "cccccccc-0000-4000-8000-000000000001";
    let rb = "cccccccc-0000-4000-8000-000000000002";
    let rc = "cccccccc-0000-4000-8000-000000000003";
    let board = item_id(&w, 0);
    let slab = item_id(&w, 3);
    let review = |sealed: bool, bids: Value| {
        json!({ "package": { "uuid": uuid_a, "pkg": "09", "status": "open" }, "sealed": sealed, "sealed_until": null,
            "invitations": [{ "answered": true }, { "answered": true }, { "answered": true }, { "answered": false }],
            "bids": bids })
    };
    let base_bids = json!([
        { "response": ra, "bidder": "Sub One", "declined": false, "amount_cents": 420000, "excl": [board, "ghost", slab], "note": "valid 30 days", "late": false, "revision": 1 },
        { "response": rb, "bidder": "Sub Two", "declined": false, "amount_cents": 300000, "excl": [], "note": "", "late": true, "revision": 1 },
        { "response": rc, "bidder": "Sub Three", "declined": true, "amount_cents": 0, "excl": [], "note": "", "late": false, "revision": 1 }
    ]);
    let u1 = w.t.undo_stack.len();
    let sealed = merge_review(&mut w.t, &review(true, json!([]))).unwrap_or(Value::Null);
    assert!(sealed["sealed"] == json!(true) && jv::num(sealed.get("waiting")) == Some(1.0));
    assert_eq!(w.t.undo_stack.len(), u1);
    assert!(w.t.state.get("bids").is_none(), "sealed: nothing comes in");
    let m1 = merge_review(&mut w.t, &review(false, base_bids.clone())).unwrap_or(Value::Null);
    assert!(
        jv::num(m1.get("added")) == Some(2.0)
            && jv::num(m1.get("updated")) == Some(0.0)
            && jv::num(m1.get("declined")) == Some(1.0)
            && jv::num(m1.get("late")) == Some(1.0)
            && jv::num(m1.get("waiting")) == Some(1.0)
    );
    assert_eq!(w.t.undo_stack.len(), u1 + 1, "the whole merge is one undo step");
    let bids = w.t.state["bids"].as_array().cloned().unwrap_or_default();
    let b1 = bids.iter().find(|b| b["src"]["r"] == json!(ra)).cloned().unwrap_or(Value::Null);
    assert!(b1["bidder"] == json!("Sub One") && jv::num(b1.get("amount")) == Some(420000.0) && b1["pkg"] == json!("09"));
    assert!(same(&b1["excl"], &json!([board])), "only its own package's items are left out");
    assert!(b1["note"] == json!("valid 30 days") && jv::num(b1["src"].get("v")) == Some(1.0) && b1["src"]["late"] == json!(false));
    let b2 = bids.iter().find(|b| b["src"]["r"] == json!(rb)).cloned().unwrap_or(Value::Null);
    assert_eq!(b2["src"]["late"], json!(true));
    let n1 = bids.len();
    let again = merge_review(&mut w.t, &review(false, base_bids.clone())).unwrap_or(Value::Null);
    assert!(jv::num(again.get("added")) == Some(0.0) && jv::num(again.get("updated")) == Some(0.0));
    assert_eq!(w.t.undo_stack.len(), u1 + 1, "merging the same answer again is no undo step");
    assert_eq!(w.t.state["bids"].as_array().map(Vec::len), Some(n1));
    let b1_id = b1["id"].as_str().unwrap_or("").to_string();
    assert!(update_bid(&mut w.t, &b1_id, &json!({ "amount": 410000 }), None).unwrap_or(false));
    merge_review(&mut w.t, &review(false, base_bids.clone())).unwrap_or(Value::Null);
    assert_eq!(
        jv::num(w.t.state["bids"].as_array().and_then(|l| l.iter().find(|b| b["src"]["r"] == json!(ra))).and_then(|b| b.get("amount"))),
        Some(410000.0),
        "the estimator's own edit stays until the bidder sends a new version"
    );
    let m3 = merge_review(&mut w.t, &review(false, json!([
        { "response": ra, "bidder": "Sub One", "declined": false, "amount_cents": 400000, "excl": [], "note": "valid 30 days", "late": false, "revision": 2 } ])))
        .unwrap_or(Value::Null);
    assert_eq!(jv::num(m3.get("updated")), Some(1.0));
    let now = w.t.state["bids"].as_array().and_then(|l| l.iter().find(|b| b["src"]["r"] == json!(ra))).cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(now.get("amount")), Some(400000.0));
    assert_eq!(jv::num(now["src"].get("v")), Some(2.0));
    assert_eq!(w.t.state["bids"].as_array().map(Vec::len), Some(n1));
    set_award(&mut w.t, "09", Some(&b1_id), None).unwrap_or(false);
    let e = est(&w.t);
    assert_eq!(jv::num(apply_awards(&w.t.state, &e).get("subTotal")), Some(400000.0));
    merge_review(&mut w.t, &review(false, json!([
        { "response": ra, "bidder": "Sub One", "declined": false, "amount_cents": 380000, "excl": [], "note": "valid 30 days", "late": false, "revision": 3 } ])))
        .unwrap_or(Value::Null);
    let e2 = est(&w.t);
    assert_eq!(jv::num(apply_awards(&w.t.state, &e2).get("subTotal")), Some(380000.0));
    let wrong =
        merge_review(&mut w.t, &json!({ "package": { "uuid": "bad", "pkg": "09" }, "bids": [{ "response": ra }] })).unwrap_or(Value::Null);
    assert!(jv::num(wrong.get("added")) == Some(0.0) && jv::num(wrong.get("updated")) == Some(0.0));
    // a forged src is dropped by clean_bids
    let items = w.t.state["items"].as_array().cloned().unwrap_or_default();
    let forged =
        clean_bids(&json!([{ "id": "v1", "pkg": "09", "bidder": "x", "amount": 1, "src": { "p": "x", "r": "y", "v": -3 } }]), &items);
    assert!(forged.len() == 1 && forged[0].get("src").is_none());
}
