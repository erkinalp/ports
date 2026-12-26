//! The page side of the Learned dialog's find (learn-ui.js `find`): a learned symbol's template searched over two
//! generated sheets through `cc_io_takeoff::learn_page`, its scales (`learn::search_scales`), the already-counted
//! spots rejected and a page too large at the symbol's size skipped.

mod common;
use cc_io_takeoff::learn_page::{FindSheet, find_run};
use cc_io_takeoff::pdfread;
use cc_takeoff::matcher;
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn near(a: f64, b: f64, t: f64) -> bool {
    (a - b).abs() <= t
}

/// The template of the square at `(x, y)` 20 × 20 pt on page `idx`, cut from the page rendered at `w` (as Auto count
/// cuts the symbol the person boxed), packed as the learn section keeps a symbol.
fn square_symbol(doc: &pdfread::Doc, info: &pdfread::PageInfo, idx: usize, x: f64, y: f64, w: f64) -> (Value, Value) {
    let src = pdfread::render_ink(doc, idx, w * info.user_unit).unwrap_or_else(|e| panic!("render: {e}"));
    let tr = &info.transform;
    let (a, b) = (pdfread::to_viewport(tr, x, y), pdfread::to_viewport(tr, x + 20.0, y + 20.0));
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    let tpl = matcher::trim(&matcher::crop(&src, x0 * w, y0 * w, (x1 - x0) * w, (y1 - y0) * w), 0.08).img;
    assert!(tpl.w >= 4 && tpl.h >= 4 && tpl.w <= 160 && tpl.h <= 160, "template {}×{}", tpl.w, tpl.h);
    let data: Vec<f64> = tpl.data.iter().map(|v| f64::from(*v)).collect();
    let tpl_v = json!({ "w": tpl.w as f64, "h": tpl.h as f64, "data": data });
    let packed = cc_takeoff::learn::pack_template(&tpl_v);
    (packed, tpl_v)
}

#[test]
fn a_learned_symbol_is_found_on_every_sheet_and_its_counted_spots_are_left_out() {
    // Page 0: one square. Page 1: three squares and a thin bar (not the symbol).
    let p0 = "0 0 0 RG 1 w 25 143 20 20 re S\n";
    let p1 = "0 0 0 RG 1 w 150 100 20 20 re S\n150 40 20 20 re S\n220 140 20 20 re S\n60 60 40 8 re S\n";
    let pages = vec![Page::new(300.0, 200.0, p0), Page::new(300.0, 200.0, p1)];
    let bytes = pdf(&pages, "", &[]);
    let doc = pdfread::open(&bytes).unwrap_or_else(|e| panic!("open: {e}"));
    let infos = pdfread::pages(&doc);
    assert_eq!(infos.len(), 2);
    // the template is the square on page 0 at 1 px per PDF unit
    let (packed, raw) = square_symbol(&doc, &infos[0], 0, 25.0, 143.0, 1.0);
    assert_eq!(raw.get("w").and_then(Value::as_f64), Some(20.0));
    let sym = json!({
        "id": "s1",
        "item": { "name": "Door", "color": "#123456", "unit": "EA" },
        "tpl": packed,
        "px": 1.0,
        "ft": null,
        "th": 0.75,
    });
    let arc = Arc::new(bytes.clone());
    let targets = vec![
        FindSheet { key: "h:0".into(), info: infos[0].clone(), bytes: Arc::clone(&arc), ft: None },
        FindSheet { key: "h:1".into(), info: infos[1].clone(), bytes: Arc::clone(&arc), ft: None },
    ];
    let state = json!({ "items": [], "marks": [] });
    let r = find_run(&state, &sym, None, &targets).unwrap_or_else(|e| panic!("find: {e}"));
    let all = r.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(!all.is_empty(), "the square is found: {r}");
    // the JS keeps every rotation's candidate in `ac.cands` and `suppress(threshold)` settles the overlaps in the
    // review, so a symmetric square comes back once per right angle: distinct spots are what matters here
    let mut spots: Vec<(String, i64, i64)> = Vec::new();
    for m in &all {
        assert!(num(m, "score") >= 0.5, "over the floor: {m}");
        assert_eq!(m.get("dup"), Some(&json!(false)), "nothing is counted yet: {m}");
        let bx = m.get("bx").and_then(Value::as_array).cloned().unwrap_or_default();
        let (bx0, by0) = (bx.first().and_then(Value::as_f64).unwrap_or(f64::NAN), bx.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN));
        assert!((0.0..=300.0).contains(&bx0) && (0.0..=200.0).contains(&by0), "the box is on the page: {m}");
        assert!(near(bx.get(2).and_then(Value::as_f64).unwrap_or(0.0), 20.0, 3.0), "the box is the square: {m}");
        assert!(near(bx.get(3).and_then(Value::as_f64).unwrap_or(0.0), 20.0, 3.0), "the box is the square: {m}");
        let sheet = m.get("sheet").and_then(Value::as_str).unwrap_or("").to_string();
        assert!(sheet == "h:0" || sheet == "h:1");
        let c = m.get("center").and_then(Value::as_array).cloned().unwrap_or_default();
        let (cx, cy) = (c.first().and_then(Value::as_f64).unwrap_or(f64::NAN), c.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN));
        let k = (sheet, (cx * 4.0).round() as i64, (cy * 4.0).round() as i64);
        if !spots.contains(&k) {
            spots.push(k);
        }
    }
    assert_eq!(spots.len(), 4, "one square on page 0 and three on page 1: {spots:?}");
    let has = |sheet: &str, x: f64, y: f64| {
        spots.iter().any(|(s, cx, cy)| s == sheet && near(*cx as f64 / 4.0, x, 2.5) && near(*cy as f64 / 4.0, y, 2.5))
    };
    assert!(has("h:0", 35.0, 153.0), "page 0's square at (25,143)-(45,163): {spots:?}");
    assert!(has("h:1", 160.0, 110.0), "page 1's square at (150,100): {spots:?}");
    assert!(has("h:1", 160.0, 50.0), "page 1's square at (150,40): {spots:?}");
    assert!(has("h:1", 230.0, 150.0), "page 1's square at (220,140): {spots:?}");
    assert_eq!(r.get("skipped").and_then(Value::as_u64), Some(0));

    // One of page 1's squares is already counted for the item: that spot's candidates are dups, the others are not.
    let hit = all.iter().find(|m| m.get("sheet").and_then(Value::as_str) == Some("h:1")).cloned().unwrap_or(Value::Null);
    let center = hit.get("center").and_then(Value::as_array).cloned().unwrap_or_default();
    let cx = center.first().and_then(Value::as_f64).unwrap_or(0.0);
    let cy = center.get(1).and_then(Value::as_f64).unwrap_or(0.0);
    let state = json!({
        "items": [{ "id": "i1", "name": "Door", "type": "count" }],
        "marks": [{ "id": "m1", "item": "i1", "sheet": "h:1", "kind": "count", "pts": [{ "x": cx, "y": cy }] }],
    });
    let r = find_run(&state, &sym, Some("i1"), &targets).unwrap_or_else(|e| panic!("find: {e}"));
    let all = r.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
    let dups = all.iter().filter(|m| m.get("dup") == Some(&json!(true))).count();
    let not_dups = all.iter().filter(|m| m.get("dup") == Some(&json!(false))).count();
    assert!(dups > 0, "the hand mark's spot is a dup: {r}");
    assert!(not_dups > 0, "the other spots are not: {r}");
    for m in &all {
        let dup = m.get("dup") == Some(&json!(true));
        let c = m.get("center").and_then(Value::as_array).cloned().unwrap_or_default();
        let (mx, my) = (c.first().and_then(Value::as_f64).unwrap_or(0.0), c.get(1).and_then(Value::as_f64).unwrap_or(0.0));
        let at_mark = near(mx, cx, 2.5) && near(my, cy, 2.5);
        assert_eq!(dup, at_mark, "dup is the spot the count mark is at: {m}");
    }

    // A page too large at the symbol's size is skipped (40 M pixels: 3000 × 3000 at 10 px per unit).
    let mut big = infos[1].clone();
    big.width = 3000.0;
    big.height = 3000.0;
    let mut sym10 = sym.clone();
    sym10["px"] = json!(10.0);
    let big_targets = vec![FindSheet { key: "h:1".into(), info: big, bytes: arc, ft: None }];
    let r = find_run(&state, &sym10, Some("i1"), &big_targets).unwrap_or_else(|e| panic!("find: {e}"));
    assert_eq!(r.get("skipped").and_then(Value::as_u64), Some(1), "too large: {r}");
    assert!(r.get("matches").and_then(Value::as_array).is_none_or(Vec::is_empty));
}
