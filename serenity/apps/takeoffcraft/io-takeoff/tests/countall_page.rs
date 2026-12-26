//! The page side of Count everything (countall-ui.js `textPieces` / `readBox`, the callbacks `runCountAll` takes):
//! a self-generated two-page PDF — a legend sheet (two symbols beside their words) and a plan sheet with copies of
//! both symbols — read through `cc_io_takeoff::countall_page`, over `cc_takeoff::legend` / `countall`.

mod common;
use cc_io_markup::jsdoc::JsDoc;
use cc_io_takeoff::countall_page::{SheetInput, read_box, run_job, text_pieces};
use cc_io_takeoff::pdfread;
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn near(a: f64, b: f64, t: f64) -> bool {
    (a - b).abs() <= t
}

#[test]
fn the_legend_is_read_and_its_symbols_counted_on_the_plan_sheet() {
    // Legend sheet: row 1 = a square beside "Fire door", row 2 = a triangle beside "Window".
    let legend = "0 0 0 RG 1 w 25 143 20 20 re S\n\
                  BT /F1 10 Tf 60 150 Td (Fire door) Tj ET\n\
                  25 103 m 45 103 l 35 123 l h S\n\
                  BT /F1 10 Tf 60 110 Td (Window) Tj ET\n";
    // Plan sheet: one square and one triangle elsewhere, plus a second square.
    let plan = "0 0 0 RG 1 w 150 100 20 20 re S\n\
                220 140 m 240 140 l 230 160 l h S\n\
                150 40 20 20 re S\n";
    let pages = vec![Page::new(300.0, 200.0, legend), Page::new(300.0, 200.0, plan)];
    let bytes = pdf(&pages, "", &[]);
    let doc = pdfread::open(&bytes).unwrap_or_else(|e| panic!("open: {e}"));
    let infos = pdfread::pages(&doc);
    assert_eq!(infos.len(), 2);
    let info = infos[0].clone();

    // textPieces places the page's words in the pixels of the viewport at the working scale
    let jd = JsDoc::open(&bytes).unwrap_or_else(|e| panic!("jsdoc: {e:?}"));
    let pieces = text_pieces(&jd, 0, &info, 3.0);
    let fire = pieces.iter().find(|p| p.get("str").and_then(Value::as_str) == Some("Fire door")).cloned().unwrap_or(Value::Null);
    assert!(near(fire.get("x0").and_then(Value::as_f64).unwrap_or(0.0), 180.0, 1.0), "Fire door x0 at 60 pt × 3: {fire}");
    assert!(
        near(fire.get("y1").and_then(Value::as_f64).unwrap_or(0.0), 150.0 + 6.0, 2.0),
        "Fire door baseline at 150 pt from the top × 3 (y1 = baseline + 0.2 × text height): {fire}"
    );
    assert!(near(fire.get("y0").and_then(Value::as_f64).unwrap_or(0.0), 123.0, 2.0), "the piece's top: {fire}");

    // readBox: the box round both rows, in PDF user units (a, b corners of the drag)
    let read = read_box(&doc, &info, &bytes, "h:0", [15.0, 95.0], [150.0, 175.0]).unwrap_or_else(|e| panic!("read_box: {e}"));
    let names: Vec<String> = read.entries.iter().filter_map(|e| e.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    assert_eq!(names, vec!["Fire door".to_string(), "Window".to_string()]);
    assert_eq!(read.side, "left", "the symbols are left of their names");
    // the second pass re-read at the scale where the smallest symbol is about 18 px
    assert!(read.w < 3.0, "the working scale was adjusted (w = {})", read.w);
    for e in &read.entries {
        assert_eq!(
            e.get("id").and_then(Value::as_str).map(str::to_string),
            Some(format!("s{}", names.iter().position(|n| n == e.get("name").and_then(Value::as_str).unwrap_or("")).unwrap_or(0) + 1))
        );
        assert!(e.get("problem").is_none_or(Value::is_null), "no symbol is a problem: {e}");
        assert_eq!(e.get("on"), Some(&json!(true)));
        let tpl = e.get("tpl").and_then(Value::as_object).cloned().unwrap_or_default();
        assert!(tpl.get("w").and_then(Value::as_u64).unwrap_or(0) >= 5, "the template has a picture: {e}");
    }

    // a box with no legend in it is refused with the eg67.err.none words
    let empty = read_box(&doc, &info, &bytes, "h:0", [200.0, 10.0], [290.0, 30.0]);
    assert!(empty.is_err());
    let tiny = read_box(&doc, &info, &bytes, "h:0", [20.0, 150.0], [22.0, 152.0]);
    assert_eq!(tiny.err().unwrap_or_default(), cc_takeoff::i18n::t("eg67.err.small"));

    // runCountAll over the two open sheets: every legend symbol on the plan sheet, nothing found in the legend box
    let sheets = vec![
        SheetInput { key: "h:0".into(), info: infos[0].clone(), bytes: Arc::new(bytes.clone()), ft: None },
        SheetInput { key: "h:1".into(), info: infos[1].clone(), bytes: Arc::new(bytes.clone()), ft: None },
    ];
    let legend = json!({"key": "h:0", "box": read.box_});
    let out = run_job(&read.entries, read.w, &legend, false, &sheets, &|_, _| {}).unwrap_or_else(|e| panic!("run: {e}"));
    let hits = out.get("hits").and_then(Value::as_array).cloned().unwrap_or_default();
    let on_legend: Vec<&Value> = hits.iter().filter(|h| h.get("sheet").and_then(Value::as_str) == Some("h:0")).collect();
    assert!(on_legend.is_empty(), "the legend's own box is blanked, its symbols are not finds: {hits:?}");
    // the run's raw finds keep every turn; the review's decide() (at the 0.75 level) suppresses the overlaps
    let d = cc_takeoff::countall::decide(&hits, &|_| 0.75);
    let kept = d.get("kept").and_then(Value::as_array).cloned().unwrap_or_default();
    let doors: Vec<&Value> = kept.iter().filter(|h| h.get("entry").and_then(Value::as_str) == Some("s1")).collect();
    let windows: Vec<&Value> = kept.iter().filter(|h| h.get("entry").and_then(Value::as_str) == Some("s2")).collect();
    assert_eq!(doors.len(), 2, "two squares on the plan sheet: {kept:?}");
    assert_eq!(windows.len(), 1, "one triangle on the plan sheet: {kept:?}");
    assert_eq!(d.get("tally").and_then(|t| t.get("all")).and_then(Value::as_u64), Some(3));
    // the first square is at PDF user x 150..170, y 100..120 (the second at y 40..60)
    let mut ys: Vec<f64> = doors.iter().map(|h| h.get("y").and_then(Value::as_f64).unwrap_or(0.0)).collect();
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    assert!(near(ys[0], 40.0, 3.0), "the lower square's y: {ys:?}");
    assert!(near(ys[1], 100.0, 3.0), "the upper square's y: {ys:?}");
    for h in doors.iter().chain(windows.iter()) {
        let (x, y, w, hh) = (
            h.get("x").and_then(Value::as_f64).unwrap_or(0.0),
            h.get("y").and_then(Value::as_f64).unwrap_or(0.0),
            h.get("w").and_then(Value::as_f64).unwrap_or(0.0),
            h.get("h").and_then(Value::as_f64).unwrap_or(0.0),
        );
        assert!(w > 18.0 && w < 32.0 && hh > 18.0 && hh < 32.0, "the find's box is the symbol (plus the template's 2 px pad): {h}");
        assert!(x > 140.0 && y > 30.0, "in PDF user space: {h}");
    }
}
