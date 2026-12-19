//! The pagesize test of MarkupCraft 0.14.0 (`tests/lib/pagesize/test/pagesize.test.mjs`), ported: the ISO tables
//! against their definitions, no two names within the tolerance, real pages in points, user units, the size text
//! and the groups by size.

use cc_takeoff::pagesize::{SIZES, group_by_size, page_size, pt_to_mm, size_text};

fn get(name: &str) -> &'static cc_takeoff::pagesize::Size {
    SIZES.iter().find(|s| s.name == name).unwrap()
}
fn pt(w: f64, h: f64) -> cc_takeoff::pagesize::PageSize {
    page_size(w, h, 1.0, 2.0)
}

#[test]
fn iso_tables_and_tolerance() {
    let mut a = [2f64.powf(-0.25) * 1000.0, 2f64.powf(0.25) * 1000.0];
    let b0 = [1000.0, 1000.0 * std::f64::consts::SQRT_2];
    let a0 = a;
    for i in 0..=7 {
        let s = get(&format!("A{i}"));
        assert!((s.w - a[0]).abs() <= 1.0 && (s.h - a[1]).abs() <= 1.0, "A{i} {}x{}", s.w, s.h);
        a = [a[1] / 2.0, a[0]];
    }
    let mut b = b0;
    for i in 0..=6 {
        let s = get(&format!("B{i}"));
        assert!((s.w - b[0]).abs() <= 1.0 && (s.h - b[1]).abs() <= 1.0, "B{i}");
        b = [b[1] / 2.0, b[0]];
    }
    let mut c = [(a0[0] * b0[0]).sqrt(), (a0[1] * b0[1]).sqrt()];
    for i in 0..=6 {
        let s = get(&format!("C{i}"));
        assert!((s.w - c[0]).abs() <= 1.0 && (s.h - c[1]).abs() <= 1.0, "C{i}");
        c = [c[1] / 2.0, c[0]];
    }
    for p in SIZES {
        for q in SIZES {
            if !std::ptr::eq(p, q) {
                assert!((p.w - q.w).abs().max((p.h - q.h).abs()) > 4.0, "{} too near {}", p.name, q.name);
            }
        }
    }
}

#[test]
fn real_pages() {
    assert_eq!(pt(595.276, 841.89).name, Some("A4"));
    assert_eq!(pt(595.0, 842.0).orient, "portrait");
    assert_eq!(pt(842.0, 595.0).name, Some("A4"));
    assert_eq!(pt(842.0, 595.0).orient, "landscape");
    assert_eq!(pt(612.0, 792.0).name, Some("ANSI A"));
    assert_eq!(pt(792.0, 1224.0).name, Some("ANSI B"));
    assert_eq!(pt(2384.0, 3370.0).name, Some("A0"));
    assert_eq!(pt(1224.0, 1584.0).name, Some("ANSI C"));
    assert_eq!(pt(1296.0, 1728.0).name, Some("ARCH C"));
    assert_eq!(pt(2592.0, 3456.0).name, Some("ARCH E"));
    assert_eq!(pt(2448.0, 3168.0).name, Some("ANSI E"));
    let custom = pt(700.0, 1000.0);
    assert!(custom.custom && custom.name.is_none() && custom.near_name.is_some());
    let none = pt(0.0, 0.0);
    assert!(none.custom && none.near_name.is_none());
    assert!((pt_to_mm(72.0, 1.0) - 25.4).abs() < 1e-9);
    assert!((pt_to_mm(72.0, 2.0) - 50.8).abs() < 1e-9);
    assert_eq!(page_size(297.64, 420.945, 2.0, 2.0).name, Some("A4"));
    assert_eq!(size_text(&pt(595.276, 841.89)), "210 × 297 mm (8.27 × 11.69 in)");
}

#[test]
fn groups() {
    let mk = |k: &str, w: f64, h: f64| (k.to_string(), Some(pt(w, h)));
    let g = group_by_size(&[
        mk("a", 842.0, 595.0),
        mk("b", 595.0, 842.0),
        mk("c", 842.0, 595.0),
        mk("d", 612.0, 792.0),
        mk("e", 700.0, 1000.0),
        mk("f", 701.0, 1000.0),
    ]);
    assert_eq!(g[0].id, "A4");
    assert_eq!(g[0].keys.len(), 3);
    assert!(!g[0].odd);
    assert!(g[1..].iter().all(|x| x.odd));
    assert_eq!(g.len(), 3);
    assert_eq!(g.iter().find(|x| x.id.starts_with("custom:")).unwrap().keys.len(), 2);
    assert!(!group_by_size(&[mk("a", 595.0, 842.0)])[0].odd);
}

#[test]
fn page_size_rows_links_groups_and_marks_odd() {
    use cc_takeoff::pagesize::*;
    let a4 = page_size(595.28, 841.89, 1.0, 2.0);
    let a3 = page_size(841.89, 1190.55, 1.0, 2.0);
    let sheets = vec![
        SizeSheet { key: "a".into(), title: "One".into(), file: "f.pdf".into(), page: 1, info: a4 },
        SizeSheet { key: "b".into(), title: "Two".into(), file: "f.pdf".into(), page: 2, info: a3 },
        SizeSheet { key: "c".into(), title: "Three".into(), file: "g.pdf".into(), page: 1, info: page_size(595.28, 841.89, 1.0, 2.0) },
    ];
    let rows = page_size_rows(&sheets);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get("size").and_then(|v| v.as_str()), Some("A4"));
    assert_eq!(rows[1].get("size").and_then(|v| v.as_str()), Some("A3"));
    assert_eq!(rows[0].get("odd").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(rows[1].get("odd").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(rows[0].get("page").and_then(|v| v.as_i64()), Some(1));
    assert!((rows[0].get("wMm").and_then(|v| v.as_f64()).unwrap_or(0.0) - 210.0).abs() < 0.1);
}

#[test]
fn size_names_use_the_named_or_custom_words() {
    use cc_takeoff::pagesize::*;
    let a4 = page_size(595.28, 841.89, 1.0, 2.0);
    assert_eq!(size_name(&a4, "Custom"), "A4");
    let custom = page_size(700.0, 900.0, 1.0, 2.0);
    assert_eq!(size_name(&custom, "Custom"), "Custom");
    let s = size_name_orient(&a4, "Custom", "Portrait");
    assert!(s.contains("A4") && s.contains("Portrait"));
    let l = size_label(&a4, "Custom", "Portrait");
    assert!(l.contains("A4") && l.contains("Portrait") && l.contains("210") && l.contains("297"), "{l}");
}
