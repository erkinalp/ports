//! The shared ui-util's text helpers (`ui-util-core.js`, 0.11 PERF.74) against the JS module's own answers (run under node).

use cc_markup::uiutil::*;

#[test]
fn the_sizes_numbers_and_lengths() {
    assert_eq!(bytes(0.0), "0 B");
    assert_eq!(bytes(1023.0), "1023 B");
    assert_eq!(bytes(1024.0), "1 KB");
    assert_eq!(bytes(1536.0), "2 KB");
    assert_eq!(bytes(1_048_575.0), "1024 KB");
    assert_eq!(bytes(1_048_576.0), "1.0 MB");
    assert_eq!(bytes(1_572_864.0), "1.5 MB");
    assert_eq!(bytes(10_485_760.0), "10.0 MB");
    assert_eq!(locale_number(0.0), "0");
    assert_eq!(locale_number(1234.5678), "1,234.568");
    assert_eq!(locale_number(1234.0), "1,234");
    assert_eq!(locale_number(-1234567.891), "-1,234,567.891");
    assert_eq!(locale_number(1.5), "1.5");
    assert_eq!(locale_number(f64::NAN), "NaN");
    assert_eq!(fmt(1.234567), "1.2346");
    assert_eq!(fmt(0.00001), "0");
    assert_eq!(fmt(-0.0000000001), "0");
    assert_eq!(fmt(1234.5), "1234.5");
    assert_eq!(fmt(f64::NAN), "");
    assert_eq!(fmt(1e-11), "0");
    assert_eq!(fmt(12.3456), "12.3456");
}

#[test]
fn dl_rows_drop_empty_values() {
    use cc_markup::uiutil::dl_rows;
    let rows = vec![
        ("A".to_string(), Some("1".to_string())),
        ("B".to_string(), None),
        ("C".to_string(), Some(String::new())),
        ("D".to_string(), Some("4".to_string())),
    ];
    let out = dl_rows(&rows);
    assert_eq!(out, vec![("A".to_string(), "1".to_string()), ("D".to_string(), "4".to_string())]);
}
