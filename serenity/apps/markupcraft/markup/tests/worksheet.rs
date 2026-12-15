//! The worksheet formula language (`worksheet.js` parseExpr/evalExpr) against the JS module run under node: the
//! ASTs of a set of expressions, the evaluated values (numbers, text, booleans, null, the #ERR/#DIV/0 codes) and the
//! parse errors.

use cc_markup::json::stringify;
use cc_markup::worksheet::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_formula_language() {
    let asts = [
        (
            "1 + 2 * 3",
            r##"{"t":"bin","op":"+","l":{"t":"num","v":1},"r":{"t":"bin","op":"*","l":{"t":"num","v":2},"r":{"t":"num","v":3}}}"##,
        ),
        ("-2^2", r##"{"t":"neg","e":{"t":"bin","op":"^","l":{"t":"num","v":2},"r":{"t":"num","v":2}}}"##),
        ("(1+2)*3", r##"{"t":"bin","op":"*","l":{"t":"bin","op":"+","l":{"t":"num","v":1},"r":{"t":"num","v":2}},"r":{"t":"num","v":3}}"##),
        ("a & \"b\"", r##"{"t":"bin","op":"&","l":{"t":"field","name":"a"},"r":{"t":"str","v":"b"}}"##),
        ("x <= 2", r##"{"t":"bin","op":"<=","l":{"t":"field","name":"x"},"r":{"t":"num","v":2}}"##),
        ("round(1.2345, 2)", r##"{"t":"fn","f":"round","args":[{"t":"num","v":1.2345},{"t":"num","v":2}]}"##),
        ("[Net area] / 2", r##"{"t":"bin","op":"/","l":{"t":"field","name":"Net area"},"r":{"t":"num","v":2}}"##),
        ("\"a\" = \"A\"", r##"{"t":"bin","op":"=","l":{"t":"str","v":"a"},"r":{"t":"str","v":"A"}}"##),
        ("2 < 10", r##"{"t":"bin","op":"<","l":{"t":"num","v":2},"r":{"t":"num","v":10}}"##),
        (
            "if(qty > 2, \"big\", \"small\")",
            r##"{"t":"fn","f":"if","args":[{"t":"bin","op":">","l":{"t":"field","name":"qty"},"r":{"t":"num","v":2}},{"t":"str","v":"big"},{"t":"str","v":"small"}]}"##,
        ),
        ("", r##"{"t":"str","v":""}"##),
    ];
    for (text, want_ast) in asts {
        let ast = parse_expr(text).unwrap_or_else(|e| panic!("parse {text}: {e}"));
        assert_eq!(stringify(&ast_to_value(&ast)), stringify(&want(want_ast)), "{text}");
    }
    let evals = [
        ("1 + 2 * 3", r##"{}"##, r##"7"##, "1 + 2 * 3"),
        ("round(1.2345, 2)", r##"{}"##, r##"1.23"##, "round(1.2345, 2)"),
        ("if(qty > 2, \"big\", \"small\")", r##"{ "qty": 5 }"##, r##""big""##, "if5"),
        ("if(qty > 2, \"big\", \"small\")", r##"{ "qty": 1 }"##, r##""small""##, "if1"),
        ("[Net area]", r##"{ "Net area": 5 }"##, r##"5"##, "bracket"),
        ("[net_area]", r##"{ "Net area": 5 }"##, r##"null"##, "underscore"),
        ("a / 0", r##"{ "a": 1 }"##, r##""#DIV/0""##, "div0"),
        ("sqrt(-1)", r##"{}"##, r##""#ERR""##, "sqrtneg"),
        ("min()", r##"{}"##, r##""#ERR""##, "min0"),
        ("concat(\"a\", 1, true)", r##"{}"##, r##""a1true""##, "concat"),
        ("upper(\"x\")", r##"{}"##, r##""X""##, "upper"),
        ("len(\"abc\")", r##"{}"##, r##"3"##, "len"),
        ("text(1.234, 3)", r##"{}"##, r##""1.234""##, "text"),
        ("not(0)", r##"{}"##, r##"true"##, "not"),
        ("and(1, 0)", r##"{}"##, r##"false"##, "and"),
        ("or(0, 2)", r##"{}"##, r##"true"##, "or"),
        ("abs(-3)", r##"{}"##, r##"3"##, "abs"),
        ("ceil(1.2)", r##"{}"##, r##"2"##, "ceil"),
        ("floor(1.8)", r##"{}"##, r##"1"##, "floor"),
        ("max(1, 5, 3)", r##"{}"##, r##"5"##, "max"),
        ("5 % 3", r##"{}"##, r##"2"##, "mod"),
        ("nope + 1", r##"{}"##, r##"1"##, "missing"),
        ("\"2\" + 1", r##"{}"##, r##"3"##, "textnum"),
        ("\"x\" + 1", r##"{}"##, r##""#ERR""##, "badnum"),
    ];
    for (expr, row, want_v, label) in evals {
        let ast = parse_expr(expr).unwrap_or_else(|e| panic!("parse {expr}: {e}"));
        let got = eval_expr(&ast, &want(row));
        assert_eq!(stringify(&got), stringify(&want(want_v)), "{label}");
    }
    let errs = [
        ("1 +", "missing at 3"),
        ("x(", "function at 0"),
        ("\"abc", "unclosed-text at 0"),
        ("[a", "unclosed-field at 0"),
        ("1 @ 2", "character at 2"),
        ("= 2", "unexpected at 0"),
    ];
    for (expr, msg) in errs {
        assert_eq!(parse_expr(expr).err(), Some(msg.to_string()), "{expr}");
    }
    let one = parse_expr("1 = 1").unwrap_or(Ast::Str(String::new()));
    assert_eq!(eval_expr(&one, &json!({})), json!(true));
}
