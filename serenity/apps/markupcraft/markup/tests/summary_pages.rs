//! The summary's "Page sizes" sheet and its By sheet Paper size column (0.10 SU.1805), pinned to summary.js.

use cc_markup::csv::{Cell, SheetRef};
use cc_markup::i18n::t0;
use cc_markup::model::{Env, make_markup};
use cc_markup::summary::{SummaryPage, summary_sheets, summary_sheets_with_pages};
use serde_json::{Map, Value, json};

fn mk(e: &mut Env, v: Value) -> cc_markup::model::Markup {
    let o: Map<String, Value> = v.as_object().cloned().unwrap_or_default();
    make_markup(e, &o)
}

#[test]
fn page_sizes_sheet_and_by_sheet_size_column_follow_summary_js() {
    let mut e = Env { now_ms: 1_791_882_000_000.0, count: 0, ..Env::default() };
    let m = mk(&mut e, json!({"sheet":"s1","type":"rect","status":"Open","author":"A","comment":"x","rect":[0,0,10,10]}));
    let sheet_of = |_: &cc_markup::model::Markup| {
        Some(SheetRef {
            title: "A-101".into(),
            file: "set.pdf".into(),
            page: Some(Cell::N(1.0)),
            size: "A4".into(),
            size_mm: "210 × 297 mm (8.27 × 11.69 in)".into(),
        })
    };
    let measure_of = |_: &cc_markup::model::Markup| String::new();
    // no pages: the old summary has no Page sizes sheet and no Paper size column
    let old = summary_sheets(&[&m], &sheet_of, &measure_of, None, &[]);
    assert_eq!(old.len(), 2);
    assert_eq!(
        old[1]["cols"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>(),
        vec![24.0, 24.0, 6.0, 9.0, 9.0, 9.0, 12.0, 11.0]
    );
    let pages = [
        SummaryPage {
            title: "A-101".into(),
            file: "set.pdf".into(),
            page: Some(Cell::N(1.0)),
            size: "A4".into(),
            mm: "210 × 297 mm (8.27 × 11.69 in)".into(),
            orient: t0("psize.orient.portrait"),
            w_mm: 210.0,
            h_mm: 297.0,
            odd: false,
        },
        SummaryPage {
            title: "A-102".into(),
            file: "set.pdf".into(),
            page: Some(Cell::N(2.0)),
            size: "Letter".into(),
            mm: "215.9 × 279.4 mm (8.50 × 11.00 in)".into(),
            orient: t0("psize.orient.landscape"),
            w_mm: 279.4,
            h_mm: 215.9,
            odd: true,
        },
    ];
    let sheets = summary_sheets_with_pages(&[&m], &sheet_of, &measure_of, None, &[], Some(&pages));
    assert_eq!(sheets.len(), 3);
    let by = &sheets[1];
    let h2 = &by["rows"][0];
    assert_eq!(h2.as_array().unwrap().last().unwrap()["v"], Value::String(t0("sum.col.size")));
    assert_eq!(
        by["cols"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>(),
        vec![24.0, 24.0, 6.0, 9.0, 9.0, 9.0, 12.0, 11.0]
    );
    let r2 = by["rows"][1].as_array().unwrap();
    assert_eq!(r2.last().unwrap(), &Value::String("A4".into()));
    let sz = &sheets[2];
    assert_eq!(sz["name"], Value::String(t0("sum.sheet.sizes")));
    assert_eq!(
        sz["cols"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>(),
        vec![24.0, 24.0, 6.0, 10.0, 10.0, 10.0, 30.0, 11.0, 14.0]
    );
    let ph = sz["rows"][0].as_array().unwrap();
    let pv: Vec<&str> = ph.iter().filter_map(|c| c.get("v").and_then(Value::as_str)).collect();
    assert_eq!(
        pv,
        vec![
            &t0("csv.sheet")[..],
            &t0("csv.file")[..],
            &t0("csv.page")[..],
            &t0("sum.col.size")[..],
            &t0("sum.col.width_mm")[..],
            &t0("sum.col.height_mm")[..],
            &t0("sum.col.size_mm")[..],
            &t0("sum.col.orient")[..],
            &t0("sum.col.odd")[..],
        ]
    );
    let row = sz["rows"][1].as_array().unwrap();
    assert_eq!(row[0], Value::String("A-101".into()));
    assert_eq!(row[1], Value::String("set.pdf".into()));
    assert_eq!(row[2].as_f64(), Some(1.0));
    assert_eq!(row[3], Value::String("A4".into()));
    assert_eq!(row[4].as_f64(), Some(210.0));
    assert_eq!(row[5].as_f64(), Some(297.0));
    assert_eq!(row[6], Value::String("210 × 297 mm (8.27 × 11.69 in)".into()));
    assert_eq!(row[7], Value::String(t0("psize.orient.portrait")));
    assert_eq!(row[8], Value::String(String::new()));
    let row2 = sz["rows"][2].as_array().unwrap();
    assert_eq!(row2[8], Value::String(t0("sum.odd.yes")));
}
