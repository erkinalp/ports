//! `report/calc.js` against the JS module run under node: the constants, meets, validate (a good report, the
//! empty lists, null, a one-result report, the bad report), problemsOf, and the exact Markdown and HTML outputs
//! plus both refusal messages.

use cc_markup::calc_report::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_calc_report() {
    assert_eq!(FORMAT, "cadcraft-calc-report");
    assert_eq!(VERSION, 1.0);
    assert_eq!(
        ENGINEER_LINE,
        "Engineer of record: ______________________________   License or registration no.: ____________________   Date: ____________"
    );
    assert_eq!(
        DISCLAIMER,
        "This calculation was made with a general-purpose design tool built from published textbook engineering. It is not a certified design and is not legal advice. The engineer of record checks every input, equation and clause against the code that applies to the job before relying on it, and signs above. No representation is made that the result is fit for any purpose."
    );
    assert_eq!(meets(5.0, Some(&want(r##"{"op":"<=","value":5}"##))), Some(true));
    assert_eq!(meets(5.0, Some(&want(r##"{"op":"<","value":5}"##))), Some(false));
    assert_eq!(meets(5.0, Some(&want(r##"{"op":">=","value":5}"##))), Some(true));
    assert_eq!(meets(5.0, Some(&want(r##"{"op":">","value":5}"##))), Some(false));
    assert_eq!(meets(5.0, Some(&want(r##"{"op":"==","value":5}"##))), None);
    assert_eq!(meets(5.0, Some(&want(r##"null"##))), None);
    assert_eq!(meets(5.0, Some(&want(r##"{"op":"<=","value":"x"}"##))), None);
    assert_eq!(meets(5.0, None), None);
    let rep = want(
        r##"{"format":"cadcraft-calc-report","version":1,"id":"R-7","title":"Cantilever 2.4 m | beam","engine":{"id":"structure","version":"0.8.1"},"inputs":[{"name":"Load | kN","symbol":"P","value":12.5,"unit":"kN"},{"name":"Length","symbol":"L","value":2.4,"unit":"m"},{"name":"Note","symbol":"","value":"simple","unit":"-"},{"name":"Tiny","symbol":"t","value":1.23456e-05,"unit":"-"},{"name":"Big","symbol":"B","value":1234567,"unit":"-"}],"equations":[{"id":"E1","text":"M = P·L","clause":"AS 1170.1 §3.2"},{"id":"E2","text":"σ = M / Z","clause":"AS 4100 5.1"}],"results":[{"name":"Moment","symbol":"M","value":30.0,"unit":"kNm","equation":"E1","clause":"§1","limit":{"op":"<=","value":40},"pass":true},{"name":"Stress","symbol":"σ","value":300.5,"unit":"MPa","equation":"E2","clause":"§2","limit":{"op":"<","value":250},"pass":false},{"name":"Deflection","symbol":"d","value":0.012,"unit":"m","equation":"E2","clause":"§3"},{"name":"Odd","symbol":"o","value":1,"unit":"-","equation":"E1","clause":"§4"}],"revisions":[{"rev":"A","date":"2026-12-01","by":"A. Eng","change":"first <issue> & draft"}]}"##,
    );
    assert_eq!(stringify(&validate(&rep)), stringify(&want(r##"{"ok":true,"errors":[]}"##)));
    assert_eq!(
        stringify(&validate(&want(
            r##"{"format":"cadcraft-calc-report","version":1,"id":"R-7","title":"Cantilever 2.4 m | beam","engine":{"id":"structure","version":"0.8.1"},"inputs":[{"name":"Load | kN","symbol":"P","value":12.5,"unit":"kN"},{"name":"Length","symbol":"L","value":2.4,"unit":"m"},{"name":"Note","symbol":"","value":"simple","unit":"-"},{"name":"Tiny","symbol":"t","value":1.23456e-05,"unit":"-"},{"name":"Big","symbol":"B","value":1234567,"unit":"-"}],"equations":[{"id":"E1","text":"M = P·L","clause":"AS 1170.1 §3.2"},{"id":"E2","text":"σ = M / Z","clause":"AS 4100 5.1"}],"results":[],"revisions":[]}"##
        ))),
        stringify(&want(
            r##"{"ok":false,"errors":["results must be a non-empty list","revisions needs at least one entry (the revision block)"]}"##
        ))
    );
    assert_eq!(stringify(&validate(&Value::Null)), stringify(&want(r##"{"ok":false,"errors":["no report"]}"##)));
    assert_eq!(
        stringify(&validate(&want(
            r##"{"format":"cadcraft-calc-report","version":1,"id":"R-7","title":"Cantilever 2.4 m | beam","engine":{"id":"structure","version":"0.8.1"},"inputs":[{"name":"Load | kN","symbol":"P","value":12.5,"unit":"kN"},{"name":"Length","symbol":"L","value":2.4,"unit":"m"},{"name":"Note","symbol":"","value":"simple","unit":"-"},{"name":"Tiny","symbol":"t","value":1.23456e-05,"unit":"-"},{"name":"Big","symbol":"B","value":1234567,"unit":"-"}],"equations":[{"id":"E1","text":"M = P·L","clause":"AS 1170.1 §3.2"},{"id":"E2","text":"σ = M / Z","clause":"AS 4100 5.1"}],"results":[{"name":"r","value":1,"unit":"-","equation":"E1","clause":"§","limit":{"op":"<=","value":5},"pass":true}],"revisions":[{"rev":"A","date":"2026-12-01","by":"A. Eng","change":"first <issue> & draft"}]}"##
        ))),
        stringify(&want(r##"{"ok":true,"errors":[]}"##))
    );
    let bad = want(
        r##"{"format":"cadcraft-calc-report","version":1,"id":"R-7","title":"","engine":{"id":"","version":"x"},"inputs":[{"name":"","unit":"","value":null}],"equations":[{"id":"E1","text":"","clause":""},{"id":"E1","text":"x","clause":"y"}],"results":[{"name":"","symbol":"s","value":null,"unit":"","equation":"E9","limit":{"op":"==","value":1}}],"revisions":[]}"##,
    );
    let bad_v = validate(&bad);
    assert_eq!(bad_v.get("ok"), Some(&Value::Bool(false)));
    assert!(bad_v.get("errors").and_then(Value::as_array).is_some_and(|a| a.len() >= 10));
    assert_eq!(
        stringify(&Value::Array(problems_of(&rep))),
        stringify(&want(
            r##"[{"id":"report:R-7:E2:σ","code":"report.limit","severity":"error","msg":{"key":"report.limit","vars":{}},"text":"Stress (σ) = 300.5 MPa does not meet < 250 (§2)","about":[{"kind":"report","id":"R-7","label":"Stress"}],"source":{"kind":"engine","name":"structure"},"req":{"op":"<","value":250,"unit":"MPa"},"found":{"value":300.5,"unit":"MPa"},"acceptable":true}]"##
        ))
    );
    let rep_minus = want(r##"{"format":"cadcraft-calc-report","version":1}"##);
    assert!(problems_of(&rep_minus).is_empty());
    assert_eq!(to_markdown(&rep), Ok("# Cantilever 2.4 m | beam\n\nEngine structure 0.8.1 · report R-7\n\n## Inputs\n\n| Input | Symbol | Value | Unit |\n|---|---|---|---|\n| Load \\| kN | P | 12.5 | kN |\n| Length | L | 2.4 | m |\n| Note |  | simple | - |\n| Tiny | t | 0.0000123456 | - |\n| Big | B | 1234570 | - |\n\n## Equations\n\n- **E1** M = P·L — AS 1170.1 §3.2\n- **E2** σ = M / Z — AS 4100 5.1\n\n## Results\n\n| Result | Symbol | Value | Unit | Equation | Clause | Limit | Meets |\n|---|---|---|---|---|---|---|---|\n| Moment | M | 30 | kNm | E1 | §1 | <= 40 | yes |\n| Stress | σ | 300.5 | MPa | E2 | §2 | < 250 | no |\n| Deflection | d | 0.012 | m | E2 | §3 |  |  |\n| Odd | o | 1 | - | E1 | §4 |  |  |\n\n## Checks\n\n- Does not meet: Stress (σ) = 300.5 MPa does not meet < 250 (§2)\n\n## Revisions\n\n| Rev | Date | By | Change |\n|---|---|---|---|\n| A | 2026-12-01 | A. Eng | first <issue> & draft |\n\n---\n\nEngineer of record: ______________________________   License or registration no.: ____________________   Date: ____________\n\nThis calculation was made with a general-purpose design tool built from published textbook engineering. It is not a certified design and is not legal advice. The engineer of record checks every input, equation and clause against the code that applies to the job before relying on it, and signs above. No representation is made that the result is fit for any purpose.\n".to_string()));
    assert_eq!(to_html(&rep), Ok("<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Cantilever 2.4 m | beam</title><body><h1>Cantilever 2.4 m | beam</h1><p>Engine structure 0.8.1 · report R-7</p><h2>Inputs</h2><table><thead><tr><th>Input</th><th>Symbol</th><th>Value</th><th>Unit</th></tr></thead><tbody><tr><td>Load | kN</td><td>P</td><td>12.5</td><td>kN</td></tr><tr><td>Length</td><td>L</td><td>2.4</td><td>m</td></tr><tr><td>Note</td><td></td><td>simple</td><td>-</td></tr><tr><td>Tiny</td><td>t</td><td>0.0000123456</td><td>-</td></tr><tr><td>Big</td><td>B</td><td>1234570</td><td>-</td></tr></tbody></table><h2>Equations</h2><ul><li><strong>E1</strong> M = P·L — AS 1170.1 §3.2</li><li><strong>E2</strong> σ = M / Z — AS 4100 5.1</li></ul><h2>Results</h2><table><thead><tr><th>Result</th><th>Symbol</th><th>Value</th><th>Unit</th><th>Equation</th><th>Clause</th><th>Limit</th><th>Meets</th></tr></thead><tbody><tr><td>Moment</td><td>M</td><td>30</td><td>kNm</td><td>E1</td><td>§1</td><td>&lt;= 40</td><td>yes</td></tr><tr><td>Stress</td><td>σ</td><td>300.5</td><td>MPa</td><td>E2</td><td>§2</td><td>&lt; 250</td><td>no</td></tr><tr><td>Deflection</td><td>d</td><td>0.012</td><td>m</td><td>E2</td><td>§3</td><td></td><td></td></tr><tr><td>Odd</td><td>o</td><td>1</td><td>-</td><td>E1</td><td>§4</td><td></td><td></td></tr></tbody></table><h2>Checks</h2><ul><li>Does not meet: Stress (σ) = 300.5 MPa does not meet &lt; 250 (§2)</li></ul><h2>Revisions</h2><table><thead><tr><th>Rev</th><th>Date</th><th>By</th><th>Change</th></tr></thead><tbody><tr><td>A</td><td>2026-12-01</td><td>A. Eng</td><td>first &lt;issue&gt; &amp; draft</td></tr></tbody></table><hr><p>Engineer of record: ______________________________   License or registration no.: ____________________   Date: ____________</p><p>This calculation was made with a general-purpose design tool built from published textbook engineering. It is not a certified design and is not legal advice. The engineer of record checks every input, equation and clause against the code that applies to the job before relying on it, and signs above. No representation is made that the result is fit for any purpose.</p></body></html>\n".to_string()));
    let mut bad_fmt = rep.clone();
    bad_fmt["format"] = Value::from("x");
    assert_eq!(to_markdown(&bad_fmt), Err("report is not valid: format must be cadcraft-calc-report".to_string()));
    assert_eq!(to_html(&bad_fmt), Err("report is not valid: format must be cadcraft-calc-report".to_string()));
}
