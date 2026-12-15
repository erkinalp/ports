//! Markdown to the report blocks (`report/md-blocks.js`) against the JS module's own answers (run under node): the
//! inline runs (bold, italic, code, escapes, the `_` word rule) and the block parser (headings, hr, table, lists,
//! quotes, continuation lines).

use cc_markup::json::stringify;
use cc_markup::md_blocks::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}

#[test]
fn the_inline_runs() {
    let runs = inline("a **bold** and *it* and _it2_ and `code` and \\*star\\* and snake_case_x and **a *b* c**");
    assert!(same(
        &Value::Array(runs),
        &json!([{ "s": "a " }, { "s": "bold", "b": true }, { "s": " and " }, { "s": "it", "i": true }, { "s": " and " }, { "s": "it2", "i": true },
            { "s": " and " }, { "s": "code", "code": true }, { "s": " and *star* and snake_case_x and " }, { "s": "a ", "b": true },
            { "s": "b", "b": true, "i": true }, { "s": " c", "b": true }])
    ));
    assert_eq!(plain_text(&inline("a **bold** c")), "a bold c");
    assert!(same(&Value::Array(inline("x *a* y")), &json!([{ "s": "x " }, { "s": "a", "i": true }, { "s": " y" }])));
    assert!(same(&Value::Array(inline("do_this_ not_close")), &json!([{ "s": "do_this_ not_close" }])));
    assert!(same(&Value::Array(inline("|a\\|b|")), &json!([{ "s": "|a|b|" }])));
}

#[test]
fn the_blocks() {
    let md = "# Title #\n\nSome **bold** text\nstill same para.\n\n---\n\n| A | B |\n| --- | :---: |\n| 1 | *two* |\n| 3 | 4 |\n\n- one\n- two\n  more of two\n- three\n\n1. first\n2. second\n\n> quoted **x**\n\n#### Deep\n";
    assert!(same(
        &Value::Array(parse_markdown(md)),
        &json!([
            { "t": "h", "level": 1, "runs": [{ "s": "Title" }] },
            { "t": "p", "runs": [{ "s": "Some " }, { "s": "bold", "b": true }, { "s": " text still same para." }] },
            { "t": "hr" },
            { "t": "table", "head": [[{ "s": "A" }], [{ "s": "B" }]], "align": ["l", "c"],
              "rows": [[[{ "s": "1" }], [{ "s": "two", "i": true }]], [[{ "s": "3" }], [{ "s": "4" }]]] },
            { "t": "ul", "items": [[{ "s": "one" }], [{ "s": "two" }, { "s": " " }, { "s": "more of two" }], [{ "s": "three" }]] },
            { "t": "ol", "items": [[{ "s": "first" }], [{ "s": "second" }]] },
            { "t": "quote", "runs": [{ "s": "quoted " }, { "s": "x", "b": true }] },
            { "t": "h", "level": 4, "runs": [{ "s": "Deep" }] }
        ])
    ));
    assert!(same(
        &Value::Array(parse_markdown("| a\\|b | c |\n|---|---|\n| 1 | 2 |")),
        &json!([{ "t": "table", "head": [[{ "s": "a|b" }], [{ "s": "c" }]], "align": ["l", "l"], "rows": [[[{ "s": "1" }], [{ "s": "2" }]]] }])
    ));
    assert!(same(&Value::Array(parse_markdown("|x|y|\n|--|--|\n|1|2|")), &json!([{ "t": "p", "runs": [{ "s": "|x|y| |--|--| |1|2|" }] }])));
    assert!(parse_markdown("").is_empty());
}
