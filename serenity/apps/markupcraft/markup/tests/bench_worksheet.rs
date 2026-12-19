//! The `markup-worksheet` benchmark family (`benchmarks/markup-worksheet/cases.json`): the worksheet
//! engine's cleaning, running, CSV/XLSX and paper-mm layout on the recorded cases. Prints the family
//! score (`markup-worksheet: N/M passed`) and fails on the first case that differs (with its id).

use cc_markup::json::stringify;
use cc_markup::worksheet::*;
use serde_json::Value;

fn val(c: &Value, k: &str) -> Value {
    c.get(k).cloned().unwrap_or(Value::Null)
}

fn opt(c: &Value, k: &str, d: f64) -> f64 {
    c.get(k).and_then(Value::as_f64).unwrap_or(d)
}

#[test]
fn the_worksheet_family() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../benchmarks/markup-worksheet/cases.json");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let doc: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let cases = doc.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut passed = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for c in &cases {
        let id = c.get("id").and_then(Value::as_str).unwrap_or("?").to_string();
        let srcs: Vec<String> = c
            .get("sources")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let ws = clean_worksheet(&val(c, "worksheet"), if srcs.is_empty() { None } else { Some(&srcs) });
        let exp = val(c, "expected");
        let mut ok = true;
        match (&ws, exp.get("ws")) {
            (None, Some(Value::Null)) | (None, None) => {}
            (Some(w), Some(e)) => {
                let mut good = stringify(&Value::from(w.clone())) == stringify(e);
                if good {
                    if let Some(res_exp) = exp.get("res") {
                        let res = run_worksheet(w, &val(c, "rows"));
                        good = stringify(&res) == stringify(res_exp);
                        if good {
                            let tl = c.get("csv_total_label").and_then(Value::as_str).unwrap_or("Total");
                            let al = c.get("csv_alt_label").and_then(Value::as_str).unwrap_or("Total");
                            good = to_csv(&res, tl) == exp.get("csv").and_then(Value::as_str).unwrap_or("");
                        }
                        if good {
                            let al = c.get("csv_alt_label").and_then(Value::as_str).unwrap_or("Total");
                            good = to_csv(&res, al) == exp.get("csv_alt").and_then(Value::as_str).unwrap_or("");
                        }
                        if good {
                            let name = c.get("xlsx_name").and_then(Value::as_str).unwrap_or("Worksheet");
                            let tl = c.get("csv_total_label").and_then(Value::as_str).unwrap_or("Total");
                            good = stringify(&to_xlsx_sheet(&res, name, tl)) == stringify(&val(&exp, "xlsx"));
                        }
                        if good {
                            let rows = val(c, "rows");
                            let fields: Vec<Value> = fields_of(&rows).into_iter().map(Value::from).collect();
                            good = stringify(&Value::Array(fields)) == stringify(&val(&exp, "fields"));
                        }
                        if good {
                            let lo = val(c, "layout_opts");
                            if !lo.is_null() {
                                let o = Layout {
                                    x0: opt(&lo, "x0", 0.0),
                                    y1: opt(&lo, "y1", 0.0),
                                    width: opt(&lo, "width", 180.0),
                                    row_h: opt(&lo, "row_h", 5.0),
                                    text_h: opt(&lo, "text_h", 1.8),
                                    max_rows: opt(&lo, "max_rows", 1000.0) as usize,
                                    total_label: match lo.get("total_label").and_then(Value::as_str) {
                                        Some("Total general") => "Total general",
                                        _ => "Total",
                                    },
                                };
                                good = stringify(&table_layout(&res, o)) == stringify(&val(&exp, "layout"));
                            }
                        }
                    }
                }
                ok = good;
            }
            _ => {}
        }
        if ok {
            passed += 1;
        } else {
            failed.push(id);
        }
    }
    println!("markup-worksheet: {passed}/{} passed", cases.len());
    assert!(failed.is_empty(), "failed worksheet cases: {failed:?}");
}
