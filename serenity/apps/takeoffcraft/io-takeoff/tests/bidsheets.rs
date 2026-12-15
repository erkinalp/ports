//! `packageSheetsPdf` (the JS "the sheets PDF" assertions): the sheets that hold a package's marks, marks drawn in,
//! merged into one PDF — one page for a single marked page, two for the two marked pages, and None for a package with
//! no marks; the merged file opens as a PDF with those page counts and the source's page sizes.
mod common;
use common::*;

use cc_io_takeoff::bidsheets::{SheetsFile, package_sheets_pdf};
use cc_io_takeoff::pdfread;
use cc_takeoff::model::{self, Takeoff};
use serde_json::json;

#[test]
fn the_package_sheets_pdf() {
    let pages: Vec<Page> = (0..3).map(|_| Page::new(612.0, 792.0, "")).collect();
    let bytes = pdf(&pages, "", &[]);
    let hash = pdfread::sha256_hex(&bytes);
    let mut t = Takeoff::default();
    t.add_file(&o(json!({ "hash": hash, "name": "A-100.pdf", "size": bytes.len(), "pages": 3 })));
    let sk0 = model::sheet_key(&hash, 0.0);
    let sk2 = model::sheet_key(&hash, 2.0);
    t.set_scale(&sk0, &preset("a1/4", "1/4\" = 1'-0\""), None).unwrap();
    t.set_scale(&sk2, &preset("a1/4", "1/4\" = 1'-0\""), None).unwrap();
    let base = item(&mut t, json!({ "name": "Base", "type": "count", "mat": rate("1") }));
    let wall = item(&mut t, json!({ "name": "Wall", "type": "count", "mat": rate("1") }));
    // the 09 package: one mark, on page 2
    mark(&mut t, json!({ "item": base, "sheet": sk2, "pts": [{ "x": 100, "y": 100 }] }));
    // the 05 package: one mark on page 0 and one on page 2
    mark(&mut t, json!({ "item": wall, "sheet": sk0, "pts": [{ "x": 100, "y": 100 }] }));
    mark(&mut t, json!({ "item": wall, "sheet": sk2, "pts": [{ "x": 200, "y": 200 }] }));
    let files = vec![SheetsFile::pdf(&hash, bytes.clone())];
    // 09: only the one sheet that holds its marks (1 of 3 pages)
    let one = package_sheets_pdf(&files, &t.state, &[base.clone()], true).unwrap().unwrap();
    assert_eq!(one.pages, 1);
    let d1 = pdfread::open(&one.bytes).unwrap();
    assert_eq!(pdfread::pages(&d1).len(), 1);
    assert_eq!(pdfread::pages(&d1)[0].view, [0.0, 0.0, 612.0, 792.0]);
    assert!(one.bytes.starts_with(b"%PDF-"));
    // 05: its two sheets, in order
    let two = package_sheets_pdf(&files, &t.state, &[wall.clone()], true).unwrap().unwrap();
    assert_eq!(two.pages, 2);
    let d2 = pdfread::open(&two.bytes).unwrap();
    assert_eq!(pdfread::pages(&d2).len(), 2);
    // a package with no marks has no sheets
    assert!(package_sheets_pdf(&files, &t.state, &["none".to_string()], true).unwrap().is_none());
    // a CAD file is skipped
    let cad = SheetsFile { hash: hash.clone(), bytes: bytes.clone(), kind: "cad".to_string() };
    assert!(package_sheets_pdf(&[cad], &t.state, &[base.clone()], true).unwrap().is_none());
}
