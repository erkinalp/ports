//! `changesPdf` (`qchanges.js`) — the quantity-change PDF: Letter landscape pages, the title and the two revisions,
//! the head row, the shown change lines at the JS's column x/width/alignment, truncation with `…`, repeated head
//! rows and `Page {n}` footers on page breaks, the foot rows, WinAnsi mapping and the document metadata. The same
//! diff fixture as `cc_takeoff`'s `tests/qchanges.rs` is compared against the JS test's answers; the PDF is read
//! back with this crate's reader (page count and page size) and by scanning the text operators the writer emitted,
//! with poppler's `pdftotext -layout` as an optional independent oracle.

use cc_io_takeoff::pdfmarks::Font;
use cc_io_takeoff::pdfread;
use cc_io_takeoff::qchanges_pdf::changes_pdf;
use cc_takeoff::qchanges::{diff, snapshot_of};
use serde_json::{Value, json};

fn before_est() -> Value {
    json!({ "total": 28000, "rows": [
        { "kind": "item", "itemId": "i1", "name": "Wall", "unit": "LF", "qty": 50, "qtyW": 50, "total": 25000, "mat": 50000, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i2", "name": "Doors", "unit": "EA", "qty": 4, "qtyW": 4, "total": 320000, "mat": 800000, "lab": 0, "type": "count", "error": null },
        { "kind": "component", "itemId": "i2", "compId": "k1", "name": "Truck", "unit": "EA", "qty": 2, "qtyW": 2, "total": 2000, "mat": 100000, "lab": 0, "type": "count", "error": null },
        { "kind": "condition", "itemId": "i3", "cond": "c1", "name": "Prime", "unit": "SF", "qty": 10, "qtyW": 10, "total": 1000, "mat": 10000, "lab": 0, "type": "area", "error": null },
        { "kind": "item", "itemId": "i4", "name": "Layout notes", "unit": "LF", "qty": 20, "qtyW": 20, "total": 0, "mat": 0, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i5", "name": "Broken", "unit": "EA", "qty": 1, "total": 0, "error": "bad" }
    ] })
}
fn after_est() -> Value {
    json!({ "total": 342000, "rows": [
        { "kind": "item", "itemId": "i1", "name": "Wall", "unit": "LF", "qty": 60, "qtyW": 60, "total": 30000, "mat": 50000, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i2", "name": "Doors", "unit": "EA", "qty": 3, "qtyW": 3, "total": 240000, "mat": 800000, "lab": 0, "type": "count", "error": null },
        { "kind": "component", "itemId": "i2", "compId": "k1", "name": "Truck", "unit": "EA", "qty": 2, "qtyW": 2, "total": 2000, "mat": 100000, "lab": 0, "type": "count", "error": null },
        { "kind": "condition", "itemId": "i3", "cond": "c1", "name": "Prime", "unit": "SF", "qty": 10, "qtyW": 10, "total": 1000, "mat": 10000, "lab": 0, "type": "area", "error": null },
        { "kind": "item", "itemId": "i4", "name": "Layout notes", "unit": "LF", "qty": 22, "qtyW": 22, "total": 0, "mat": 0, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i6", "name": "Added stair", "unit": "EA", "qty": 1, "qtyW": 1, "total": 1000, "mat": 100000, "lab": 0, "type": "count", "error": null }
    ] })
}

fn diff_info() -> (Value, Value) {
    let before = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let after = snapshot_of(&after_est(), "Set 2", "2026-01-20T10:00:00.000Z");
    let d = diff(&before, &after, false);
    let info = json!({ "title": "Job, \"A\"", "from": { "name": "A-101 Set 1", "date": "2026-01-05" },
        "to": { "name": "A-101 Rev 2", "date": "2026-01-19" }, "worked": "2026-01-20", "currency": "$" });
    (d, info)
}

/// A text draw read back from the content streams: where, how big, and its WinAnsi text.
#[derive(Debug, Clone)]
struct T {
    text: String,
    x: f64,
    y: f64,
    size: f64,
}

fn cp1252(b: u8) -> char {
    match b {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => 'ˆ',
        0x89 => '‰',
        0x8A => 'Š',
        0x8B => '‹',
        0x8C => 'Œ',
        0x8E => 'Ž',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x98 => '˜',
        0x99 => '™',
        0x9A => 'š',
        0x9B => '›',
        0x9C => 'œ',
        0x9E => 'ž',
        0x9F => 'Ÿ',
        _ => char::from(b),
    }
}

fn dec_hex(h: &str) -> String {
    let bytes: Vec<u8> = h
        .as_bytes()
        .chunks(2)
        .filter_map(|p| {
            let s = std::str::from_utf8(p).ok()?;
            u8::from_str_radix(s, 16).ok()
        })
        .collect();
    bytes.into_iter().map(cp1252).collect()
}

/// The draws of the file's content streams in page order (the writer stores them in page order, uncompressed):
/// each `Tm` placement followed by its `<hex> Tj`.
fn draws(bytes: &[u8]) -> Vec<T> {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut size = 0.0f64;
    let mut i = 0usize;
    while i < lines.len() {
        let l = lines.get(i).copied().unwrap_or("");
        if let Some(rest) = l.strip_suffix(" Tf") {
            if let Some(sz) = rest.split_whitespace().last().and_then(|x| x.parse::<f64>().ok()) {
                size = sz;
            }
        } else if let Some(rest) = l.strip_suffix(" Tm") {
            let v: Vec<f64> = rest.split_whitespace().filter_map(|x| x.parse::<f64>().ok()).collect();
            if let (Some(x), Some(y)) = (v.get(4), v.get(5)) {
                let next = lines.get(i.saturating_add(1)).copied().unwrap_or("");
                if let Some(hex) = next.strip_prefix('<').and_then(|r| r.strip_suffix("> Tj")) {
                    out.push(T { text: dec_hex(hex), x: *x, y: *y, size });
                }
            }
        }
        i = i.saturating_add(1);
    }
    out
}

fn find<'a>(list: &'a [T], text: &str) -> Vec<&'a T> {
    list.iter().filter(|t| t.text == text).collect()
}
fn one<'a>(list: &'a [T], text: &str) -> &'a T {
    find(list, text).into_iter().next().unwrap_or_else(|| panic!("no draw of {text:?}"))
}
fn hex_of(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02X}")).collect()
}
fn pdftotext(bytes: &[u8]) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("tc-qchg-{}-{}.pdf", std::process::id(), bytes.len()));
    std::fs::write(&dir, bytes).ok()?;
    let out = std::process::Command::new("pdftotext").arg("-layout").arg(&dir).arg("-").output().ok();
    let _ = std::fs::remove_file(&dir);
    let out = out?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn pages_text_and_layout() {
    let (d, info) = diff_info();
    assert_eq!(d["shown"].as_array().map(Vec::len), Some(6));
    let bytes = changes_pdf(&d, &info);
    let doc = pdfread::open(&bytes).expect("the report opens as a PDF");
    let pages = pdfread::pages(&doc);
    assert_eq!(pages.len(), 1, "the six changes fit one Letter landscape page");
    assert_eq!(pages.first().map(|p| p.view), Some([0.0, 0.0, 792.0, 612.0]));
    // metadata: title (the word title plus the project title), creator and producer
    for (label, s) in [("Title", "Quantity changes: Job, \"A\""), ("Creator", "TakeoffCraft"), ("Producer", "TakeoffCraft (pdf-lib)")] {
        let needle = format!("<{}>", hex_of(s));
        assert!(bytes.windows(needle.len()).any(|w| w == needle.as_bytes()), "{label} = {s:?} is in the Info dictionary");
    }
    let ts = draws(&bytes);
    // title and the revision block
    let title = one(&ts, "Quantity changes");
    assert_eq!((title.x, title.y, title.size), (40.0, 572.0, 20.0));
    let from = one(&ts, "From");
    let from_v = one(&ts, "A-101 Set 1, 2026-01-05");
    assert_eq!((from.x, from.y, from.size, from_v.x, from_v.y), (40.0, 548.0, 9.5, 100.0, 548.0));
    let to = one(&ts, "To");
    let to_v = one(&ts, "A-101 Rev 2, 2026-01-19");
    assert_eq!((to.y, to_v.y), (535.0, 535.0));
    assert_eq!(one(&ts, "Worked out").y, 522.0);
    let it = one(&ts, "Job, \"A\"");
    assert_eq!((it.x, it.y, it.size), (40.0, 509.0, 9.5), "the project title as its own line, in grey");
    // the head row: left-aligned words at their column x, right-aligned ones at their column's right edge
    let y_head = 488.0;
    for (word, x) in [("Item", 40.0), ("Status", 295.0), ("Unit", 355.0)] {
        let t = one(&ts, word);
        assert_eq!((t.x, t.y, t.size), (x, y_head, 8.5), "{word}");
    }
    for (word, right) in [("Before", 470.0), ("Now", 545.0), ("Difference", 620.0), ("Percent", 675.0), ("Money differen…", 752.0)] {
        let t = one(&ts, word);
        assert_eq!((t.y, t.size), (y_head, 8.5), "{word}");
        assert!((t.x - (right - Font::Bold.width(word, 8.5))).abs() < 1e-6, "{word} right-aligned to {right}");
    }
    // the first body line: Wall, Changed, LF, 50, 60, 10, 20, 50.00
    let y_row = 473.0;
    let wall = one(&ts, "Wall");
    assert_eq!((wall.x, wall.y, wall.size), (40.0, y_row, 8.5));
    assert_eq!((one(&ts, "Changed").x, one(&ts, "Changed").y), (295.0, y_row));
    assert_eq!((one(&ts, "LF").x, one(&ts, "LF").y), (355.0, y_row));
    for (text, right) in [("50", 470.0), ("60", 545.0), ("10", 620.0), ("20", 675.0), ("50.00", 752.0)] {
        let hits: Vec<&T> = ts.iter().filter(|t| t.text == text && (t.y - y_row).abs() < 1e-6).collect();
        assert_eq!(hits.len(), 1, "{text} once on the Wall line");
        let t = hits[0];
        let w = Font::Regular.width(text, 8.5);
        assert!((t.x - (right - w)).abs() < 1e-6, "{text} right-aligned to {right}");
    }
    // the foot: net change in money, the LF net, counts, the two estimate totals; and the page footer
    assert!(find(&ts, "Net change in money").len() == 1);
    assert!(find(&ts, "Net change in LF").len() == 1);
    let counts = one(&ts, "1 new, 0 gone, 3 changed, 2 unchanged");
    assert_eq!(counts.y, one(&ts, "Items").y);
    assert!(find(&ts, "Estimate total before").len() == 1 && find(&ts, "Estimate total now").len() == 1);
    let page = one(&ts, "Page 1");
    assert_eq!((page.x, page.y, page.size), (712.0, 18.0, 8.0));
    // the two rules the page draws: the head rule (0.6, rule grey) and the foot rule (0.8, ink)
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("40 484 m\n752 484 l\nS\n") || raw.contains("40 484 m\n40 484 m\n752 484 l\nS\n"), "the head rule at y - 4");
    assert!(raw.contains("40 402 m\n40 402 m\n752 402 l\nS\n"), "the foot rule above the foot rows at y + 8");

    match pdftotext(&bytes) {
        None => eprintln!("pdftotext not installed: the layout oracle is skipped"),
        Some(txt) => {
            let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
            let flat = squash(&txt);
            assert!(
                flat.contains("Quantity changes") && flat.contains("A-101 Set 1, 2026-01-05") && flat.contains("A-101 Rev 2, 2026-01-19")
            );
            assert!(flat.contains("Wall Changed LF 50 60 10 20 50.00"), "{flat}");
            assert!(flat.contains("Net change in money") && flat.contains("1 new, 0 gone, 3 changed, 2 unchanged"), "{flat}");
            assert!(txt.contains("Page 1"), "{txt}");
        }
    }
}

#[test]
fn page_breaks_repeat_the_head_and_text_truncates() {
    let long = format!("{}END", "W".repeat(100));
    let lines: Vec<Value> = (0..150)
        .map(|i| {
            let name = match i {
                0 => long.clone(),
                1 => "Café € Φ".to_string(),
                _ => format!("Item {i}"),
            };
            json!({ "key": format!("i:{i}"), "name": name, "unit": "LF", "qty": i, "total": 0, "rated": false, "kind": "item", "item": format!("i{i}") })
        })
        .collect();
    // the 150 lines were in the old takeoff and none is now: every line is "gone"
    let before = json!({ "label": "Before", "when": "w", "total": 0, "lines": lines });
    let after = json!({ "label": "After", "when": "w", "total": 0, "lines": [] });
    let d = diff(&before, &after, false);
    assert_eq!(d["shown"].as_array().map(Vec::len), Some(150));
    let info = json!({ "title": "Many", "from": { "name": "Old set", "date": "2026-01-05" },
        "to": { "name": "New set", "date": "2026-01-19" }, "worked": "2026-01-20" });
    let bytes = changes_pdf(&d, &info);
    let doc = pdfread::open(&bytes).expect("the long report opens");
    let pages = pdfread::pages(&doc).len();
    assert!(pages >= 3, "150 lines run over several pages ({pages})");
    let ts = draws(&bytes);
    // split the draws by page footer ("Page n", the last draw of each page)
    let mut groups: Vec<Vec<T>> = vec![Vec::new()];
    for t in &ts {
        if let Some(g) = groups.last_mut() {
            g.push(t.clone());
        }
        if t.text.starts_with("Page ") && (t.y - 18.0).abs() < 1e-6 {
            groups.push(Vec::new());
        }
    }
    groups.retain(|g| !g.is_empty());
    assert_eq!(groups.len(), pages, "one group per page");
    for (p, g) in groups.iter().enumerate() {
        let n = p.saturating_add(1);
        let foot = g.last().expect("the footer closes every page");
        assert_eq!((foot.text.as_str(), foot.x, foot.y, foot.size), (format!("Page {n}").as_str(), 712.0, 18.0, 8.0));
        // the head row is repeated at the top of every page after the first (on the first it is below the revision block)
        let head = g.iter().find(|t| t.text == "Item").expect("a head row on every page");
        let want_y = if n == 1 { 488.0 } else { 572.0 };
        assert_eq!((head.y, head.size), (want_y, 8.5), "head row on page {n}");
    }
    // 150 body rows, each with the status word "Gone"
    assert_eq!(ts.iter().filter(|t| t.text == "Gone").count(), 150);
    // the long name is cut to the 250 pt column with an ellipsis; the full text is not written
    let cut_draw = ts.iter().find(|t| t.text.starts_with("WW")).expect("the long name is drawn");
    assert!(cut_draw.text.ends_with('…'), "{:?}", cut_draw.text);
    assert!(!cut_draw.text.contains("END") && cut_draw.text.contains('W'));
    assert!(Font::Regular.width(&cut_draw.text, 8.5) <= 250.0 + 1e-6, "the cut name fits its column");
    assert!(!ts.iter().any(|t| t.text == long), "the untruncated name is not in the file");
    // WinAnsi: é and € print, Φ becomes ?
    let u = ts.iter().find(|t| t.text.starts_with("Café")).expect("the accented line is drawn");
    assert_eq!(u.text, "Café € ?");
    // the foot rows: the net change, the counts and the two estimate totals (the totals may move to a page of their own)
    assert!(ts.iter().any(|t| t.text == "Net change in money"));
    assert!(ts.iter().any(|t| t.text == "0 new, 150 gone, 0 changed, 0 unchanged"));
    let last = groups.last().expect("a last page");
    assert!(last.iter().any(|t| t.text == "Estimate total before") && last.iter().any(|t| t.text == "Estimate total now"));
}
