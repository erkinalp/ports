//! The shared text helpers (`util.js`, 0.11 PERF.74) against the JS module's own answers (run under node): HTML and XML
//! escaping, the C0 drop, the CSV cell with its formula guard.

use cc_markup::util::*;
use serde_json::{Value, json};

fn s(v: &Value) -> String {
    let x = v.as_str().unwrap_or("");
    x.to_string()
}

#[test]
fn escaping_and_cells() {
    assert_eq!(esc(Some(&json!("<a href=\"x\">&'</a>"))), "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;");
    assert_eq!(esc(Some(&Value::Null)), "");
    assert_eq!(esc(None), "");
    assert_eq!(esc(Some(&json!(12))), "12");
    assert_eq!(esc(Some(&json!(""))), "");
    assert_eq!(esc_xml(Some(&json!("<a & \"b\"> 'c'"))), "&lt;a &amp; &quot;b&quot;&gt; 'c'");
    assert_eq!(esc_xml(Some(&Value::Null)), "null");
    assert_eq!(esc_xml_clean(Some(&json!("a\u{0}b\tc\u{8}d<&\""))), "ab\tcd&lt;&amp;&quot;");
    assert_eq!(esc_xml_clean(Some(&json!("x\u{7f}y"))), "x\u{7f}y");
    assert_eq!(csv_cell(Some(&json!("a,b"))), "\"a,b\"");
    assert_eq!(csv_cell(Some(&json!("a\"b"))), "\"a\"\"b\"");
    assert_eq!(csv_cell(Some(&json!("=1+1"))), "'=1+1");
    assert_eq!(csv_cell(Some(&json!("-2"))), "'-2");
    assert_eq!(csv_cell(Some(&json!("\t3"))), "'\t3");
    assert_eq!(csv_cell(Some(&json!("plain"))), "plain");
    assert_eq!(csv_cell(Some(&Value::Null)), "");
    assert_eq!(csv_cell(Some(&json!("line\nbreak"))), "\"line\nbreak\"");
    let _ = s;
}
