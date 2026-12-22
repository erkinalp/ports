//! inlet.js (C12): gutter flow and spread, the frontal flow, the inlets on grade and in a sag, the inlet runner, the
//! bypass loop check and the cleaner — against the reference JS in Node.

use cc_civil::inlet::{
    KINDS, LOCATIONS, bypass_loop, clean_inlet, frontal_flow, gutter, gutter_flow, inlet_defaults, inlet_in_sag, inlet_on_grade, run_inlet,
};
use cc_civil::project::js_stringify;
use serde_json::{Value, json};

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                near_same(x, y, tol, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let ka: Vec<&String> = a.keys().collect();
            let kb: Vec<&String> = b.keys().collect();
            assert_eq!(ka, kb, "{path}: keys / order");
            for (k, v) in a {
                near_same(v, &b[k], tol, &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

#[test]
fn the_inlet_gutter_grade_sag_runner_bypass_and_cleaner() {
    let tol = 1e-9;
    assert_eq!(KINDS, ["grate", "curb", "slotted", "combined"]);
    assert_eq!(LOCATIONS, ["grade", "sag"]);
    same(
        &inlet_defaults("ft"),
        &json!({ "kind": "grate", "location": "grade", "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } }),
        "INLET_DEFAULTS ft",
    );
    same(
        &inlet_defaults("m"),
        &json!({ "kind": "grate", "location": "grade", "L": 0.6, "W": 0.6, "Vo": 0.8, "open": 0.5, "h": 0.15, "Lc": 0.6, "clog": 0, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } }),
        "INLET_DEFAULTS m",
    );
    // ---- gutterFlow: the plain gutter, a depressed section (the wedge then Sx), both units
    let gf = json!([
        gutter_flow(6.0, 0.02, 0.02, 0.016, None, "ft"),
        gutter_flow(6.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 2, "a": 0.05 })), "ft"),
        gutter_flow(1.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 2, "a": 0.05 })), "ft"),
        gutter_flow(0.6, 0.02, 0.02, 0.016, Some(&json!({ "W": 0.6, "a": 0.06 })), "m"),
        gutter_flow(5.0, 0.03, 0.01, 0.013, None, "m")
    ]);
    near_same(
        &gf,
        &json!([0.8670344811642463, 1.1388914161162556, 0.028179756223405485, 0.024847818791710444, 0.6123972926410383]),
        tol,
        "gutterFlow",
    );
    // ---- gutter: spread, depth, area, velocity, Eo
    near_same(
        &gutter(3.0, 0.02, 0.02, 0.016, Some(&json!({})), "ft"),
        &json!({ "T": 9.556702847082587, "d": 0.19113405694165175, "A": 0.9133056930743643, "V": 3.284770940057778, "Eo": 0, "Sw": 0.02, "Q": 3 }),
        tol,
        "gutter ft: T 9.56, depth 0.191",
    );
    near_same(
        &gutter(0.5, 0.03, 0.01, 0.013, Some(&json!({})), "m"),
        &json!({ "T": 4.6338960014841675, "d": 0.13901688004452503, "A": 0.32209488228856437, "V": 1.5523376107294082, "Eo": 0, "Sw": 0.03, "Q": 0.5 }),
        tol,
        "gutter m",
    );
    near_same(
        &gutter(0.0, 0.02, 0.02, 0.016, Some(&json!({})), "ft"),
        &json!({ "T": 0, "d": 0, "A": 0, "V": 0, "Eo": 0, "Sw": 0.02, "Q": 0 }),
        tol,
        "no flow",
    );
    assert_eq!(gutter(3.0, 0.0, 0.02, 0.016, Some(&json!({})), "ft"), Value::Null, "no cross slope: null");
    near_same(
        &gutter(3.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 2, "Sw": 0.05 })), "ft"),
        &json!({ "T": 9.016661858873661, "d": 0.24033323717747324, "A": 0.8730019107726703, "V": 3.436418595401219, "Eo": 0.5612741326486645, "Sw": 0.05, "Q": 3 }),
        tol,
        "a depressed gutter by Sw: the wedge's depth at T 9.02",
    );
    near_same(
        &gutter(3.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 2, "a": 0.05 })), "ft"),
        &json!({ "T": 9.112638198783923, "d": 0.23225276397567846, "A": 0.880401749419359, "V": 3.4075352553292344, "Eo": 0.5450883826486891, "Sw": 0.045, "Q": 3 }),
        tol,
        "a depressed gutter by W and a: Sw 0.045, Eo 0.545",
    );
    near_same(
        &gutter(0.05, 0.02, 0.02, 0.016, Some(&json!({ "units": "m" })), "ft"),
        &json!({ "T": 2.3898818543527183, "d": 0.04779763708705437, "A": 0.057115352777643874, "V": 0.8754213634056557, "Eo": 0, "Sw": 0.02, "Q": 0.05 }),
        tol,
        "gutter: the gutter's own units m override the argument",
    );
    // ---- frontalFlow
    near_same(
        &json!([
            frontal_flow(2.4, 6.0, 0.02, 0.02, 0.016, None, "ft"),
            frontal_flow(2.4, 6.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 2, "a": 0.05 })), "ft"),
            frontal_flow(0.9, 2.0, 0.02, 0.02, 0.016, Some(&json!({ "W": 0.6, "a": 0.06 })), "m")
        ]),
        &json!([0.6449901430255579, 0.9168470779775666, 0.06336308083871141]),
        tol,
        "frontalFlow",
    );
    // ---- inletOnGrade
    let g = json!({ "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 });
    let sizes = json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0 });
    let grate_want = |captured: f64, bypass: f64, e: f64| json!({ "Q": 3, "T": 9.556702847082587, "d": 0.19113405694165175, "V": 3.284770940057778, "captured": captured, "bypass": bypass, "E": e, "form": "grate", "Eo": 0.4653559972635188, "Rf": 0.7684925726829556, "Rs": 0.12269084274913998 });
    near_same(
        &inlet_on_grade("grate", Some(&sizes), Some(&g), 3.0, "ft"),
        &grate_want(1.269655652450989, 1.730344347549011, 0.42321855081699633),
        tol,
        "grate on grade: 42 % captured",
    );
    near_same(
        &inlet_on_grade(
            "grate",
            Some(&json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0.3 })),
            Some(&g),
            3.0,
            "ft",
        ),
        &grate_want(0.8887589567156923, 2.111241043284308, 0.29625298557189744),
        tol,
        "grate on grade with 30 % clogging",
    );
    near_same(
        &inlet_on_grade("grate", Some(&sizes), Some(&g), 0.0, "ft"),
        &json!({ "Q": 0, "T": 0, "d": 0, "captured": 0, "bypass": 0, "E": 1, "form": "grate", "V": 0 }),
        tol,
        "no flow: the empty inlet",
    );
    near_same(
        &inlet_on_grade("curb", Some(&sizes), Some(&g), 3.0, "ft"),
        &json!({ "Q": 3, "T": 9.556702847082587, "d": 0.19113405694165175, "V": 3.284770940057778, "captured": 0.28713078334046904, "bypass": 2.7128692166595307, "E": 0.09571026111348968, "form": "curb", "LT": 36.792660161498574 }),
        tol,
        "curb: the 2 ft opening against LT 36.79",
    );
    near_same(
        &inlet_on_grade("slotted", Some(&sizes), Some(&g), 3.0, "ft"),
        &json!({ "Q": 3, "T": 9.556702847082587, "d": 0.19113405694165175, "V": 3.284770940057778, "captured": 0.28713078334046904, "bypass": 2.7128692166595307, "E": 0.09571026111348968, "form": "slotted", "LT": 36.792660161498574 }),
        tol,
        "slotted: as a curb opening",
    );
    let mut cg = grate_want(1.269655652450989, 1.730344347549011, 0.42321855081699633);
    cg["form"] = json!("combined-grate");
    near_same(&inlet_on_grade("combined", Some(&sizes), Some(&g), 3.0, "ft"), &cg, tol, "combined with Lc = L: the grate alone");
    near_same(
        &inlet_on_grade(
            "combined",
            Some(&json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 6, "clog": 0 })),
            Some(&g),
            3.0,
            "ft",
        ),
        &json!({ "Q": 3, "T": 9.556702847082587, "d": 0.19113405694165175, "V": 3.284770940057778, "captured": 1.7124568172001848, "bypass": 1.2875431827998152, "E": 0.5708189390667283, "form": "combined-sweeper", "Eo": 0.4952989665394148, "Rf": 0.8174020511405968, "Rs": 0.1330835053266346, "LT": 36.792660161498574 }),
        tol,
        "combined sweeper: the 4 ft curb opening upstream of the grate",
    );
    assert_eq!(inlet_on_grade("nope", Some(&sizes), Some(&g), 3.0, "ft"), Value::Null, "not an inlet kind: null");
    near_same(
        &inlet_on_grade("grate", Some(&sizes), Some(&g), 3.0, "m"),
        &json!({ "Q": 3, "T": 11.096426751679015, "d": 0.22192853503358032, "V": 2.4364356940496084, "captured": 1.4402982621647344, "bypass": 1.5597017378352656, "E": 0.48009942072157813, "form": "grate", "Eo": 0.41138164210672273, "Rf": 1, "Rs": 0.11674419884015012 }),
        tol,
        "grate in m: the metric coefficients",
    );
    near_same(
        &inlet_on_grade("curb", Some(&sizes), Some(&g), 0.2, "m"),
        &json!({ "Q": 0.2, "T": 4.019286168410202, "d": 0.08038572336820404, "V": 1.2380327649194236, "captured": 0.04256749724438518, "bypass": 0.15743250275561482, "E": 0.2128374862219259, "form": "curb", "LT": 16.064738717134556 }),
        tol,
        "curb in m at 0.2 m³/s",
    );
    let gd = json!({ "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 2, "a": 0.05 });
    near_same(
        &inlet_on_grade("grate", Some(&sizes), Some(&gd), 3.0, "ft"),
        &json!({ "Q": 3, "T": 9.112638198783923, "d": 0.23225276397567846, "V": 3.4075352553292344, "captured": 1.3554449517576397, "bypass": 1.6445550482423603, "E": 0.4518149839192132, "form": "grate", "Eo": 0.5450883826486891, "Rf": 0.7322770996778758, "Rs": 0.1157570877431788 }),
        tol,
        "grate with the depressed gutter",
    );
    near_same(
        &inlet_on_grade(
            "combined",
            Some(&json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 6, "clog": 0 })),
            Some(&gd),
            3.0,
            "ft",
        ),
        &json!({ "Q": 3, "T": 9.112638198783923, "d": 0.23225276397567846, "V": 3.4075352553292344, "captured": 1.9399480856069489, "bypass": 1.0600519143930511, "E": 0.6466493618689829, "form": "combined-sweeper", "Eo": 0.6005473093937502, "Rf": 0.7942028761528689, "Rs": 0.12799678091068167, "LT": 26.937959039253997 }),
        tol,
        "combined sweeper with the depressed gutter: the curb gets the wedge slope (Se) in its LT",
    );
    assert_eq!(
        inlet_on_grade("grate", Some(&sizes), Some(&json!({ "Sx": 0, "SL": 0, "n": 0.016 })), 3.0, "ft"),
        Value::Null,
        "no cross slope: null"
    );
    // ---- inletInSag
    let gs = json!({ "Sx": 0.02, "SL": 0, "n": 0.016, "W": 0, "a": 0 });
    near_same(
        &inlet_in_sag("grate", Some(&sizes), Some(&gs), 3.0, "ft"),
        &json!({ "Q": 3, "T": 15.142671606934494, "d": 0.30285343213868987, "captured": 3, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag grate: a 0.303 ft pond",
    );
    near_same(
        &inlet_in_sag("curb", Some(&sizes), Some(&gs), 3.0, "ft"),
        &json!({ "Q": 3, "T": 31.498026247371822, "d": 0.6299605249474365, "captured": 3, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag curb",
    );
    near_same(
        &inlet_in_sag("slotted", Some(&sizes), Some(&gs), 3.0, "ft"),
        &json!({ "Q": 3, "T": 31.498026247371822, "d": 0.6299605249474365, "captured": 3, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag slotted",
    );
    near_same(
        &inlet_in_sag(
            "combined",
            Some(&json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 4, "clog": 0 })),
            Some(&gs),
            5.0,
            "ft",
        ),
        &json!({ "Q": 5, "T": 15.142671606934494, "d": 0.30285343213868987, "captured": 5, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag combined",
    );
    near_same(
        &inlet_in_sag("combined", Some(&sizes), Some(&gs), 0.5, "ft"),
        &json!({ "Q": 0.5, "T": 3.7856679017336234, "d": 0.07571335803467247, "captured": 0.5, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag combined, low flow: the gutter spread at the depth",
    );
    near_same(
        &inlet_in_sag("grate", Some(&sizes), Some(&gs), 0.0, "ft"),
        &json!({ "Q": 0, "T": 0, "d": 0, "captured": 0, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag: no flow",
    );
    near_same(
        &inlet_in_sag("grate", Some(&sizes), Some(&gs), 0.2, "m"),
        &json!({ "Q": 0.2, "T": 3.693888446445527, "d": 0.07387776892891054, "captured": 0.2, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag grate in m",
    );
    near_same(
        &inlet_in_sag(
            "curb",
            Some(&json!({ "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0.5 })),
            Some(&gs),
            0.2,
            "m",
        ),
        &json!({ "Q": 0.2, "T": 13.408325232207668, "d": 0.26816650464415337, "captured": 0.2, "bypass": 0, "E": 1, "form": "orifice" }),
        tol,
        "sag curb, half clogged, in m: the orifice rules",
    );
    assert_eq!(inlet_in_sag("nope", Some(&sizes), Some(&gs), 0.2, "m"), Value::Null, "not an inlet kind");
    assert_eq!(
        inlet_in_sag("grate", Some(&sizes), Some(&json!({ "Sx": 0, "SL": 0, "n": 0.016 })), 0.2, "m"),
        Value::Null,
        "no cross slope"
    );
    near_same(
        &inlet_in_sag("grate", Some(&sizes), Some(&json!({ "Sx": 0.02, "SL": 0, "n": 0.016, "W": 2, "a": 0.05 })), 0.2, "m"),
        &json!({ "Q": 0.2, "T": 1.6417281984202343, "d": 0.07387776892891054, "captured": 0.2, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "sag grate with the depressed gutter: the wedge spread",
    );
    // ---- runInlet: on grade by location, in a sag by location or a flat gutter, null on a bad gutter
    let inlet_grade =
        json!({ "kind": "grate", "location": "grade", "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0, "gutter": g });
    near_same(
        &run_inlet(&inlet_grade, 3.0, "ft"),
        &grate_want(1.269655652450989, 1.730344347549011, 0.42321855081699633),
        tol,
        "runInlet: on grade",
    );
    let mut inlet_sag = inlet_grade.clone();
    inlet_sag["location"] = json!("sag");
    near_same(
        &run_inlet(&inlet_sag, 3.0, "ft"),
        &json!({ "Q": 3, "T": 15.142671606934494, "d": 0.30285343213868987, "captured": 3, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "runInlet: in a sag",
    );
    let mut inlet_flat = inlet_grade.clone();
    inlet_flat["gutter"] = json!({ "Sx": 0.02, "SL": 0, "n": 0.016, "W": 0, "a": 0 });
    near_same(
        &run_inlet(&inlet_flat, 3.0, "ft"),
        &json!({ "Q": 3, "T": 15.142671606934494, "d": 0.30285343213868987, "captured": 3, "bypass": 0, "E": 1, "form": "weir" }),
        tol,
        "runInlet: a flat gutter goes to the sag rules",
    );
    assert_eq!(
        run_inlet(&json!({ "kind": "grate", "location": "grade", "gutter": { "Sx": 0, "SL": 0.02, "n": 0.016 } }), 3.0, "ft"),
        Value::Null,
        "runInlet: no cross slope"
    );
    assert_eq!(run_inlet(&json!({ "kind": "grate", "location": "grade" }), 3.0, "ft"), Value::Null, "runInlet: no gutter");
    // ---- bypassLoop
    let byp = json!([
        bypass_loop(Some(
            &json!([{ "id": "a", "inlet": { "to": "b" } }, { "id": "b", "inlet": { "to": "c" } }, { "id": "c", "inlet": { "to": "a" } }])
        )),
        bypass_loop(Some(&json!([{ "id": "a", "inlet": { "to": "b" } }, { "id": "b", "inlet": { "to": "c" } }, { "id": "c" }]))),
        bypass_loop(Some(&json!([{ "id": "a", "inlet": { "to": "a" } }]))),
        bypass_loop(None),
        bypass_loop(Some(&json!([{ "id": "a", "inlet": {} }, { "id": "b" }]))),
        bypass_loop(Some(
            &json!([{ "id": "a", "inlet": { "to": "b" } }, { "id": "b", "inlet": { "to": "c" } }, { "id": "c", "inlet": { "to": "b" } }])
        ))
    ]);
    same(&byp, &json!(["a", null, "a", null, null, "b"]), "bypassLoop: the first structure on a chain that comes back");
    // ---- cleanInlet
    near_same(
        &clean_inlet(
            Some(
                &json!({ "kind": "curb", "location": "sag", "L": 3, "W": 1.5, "Vo": 2, "open": 0.4, "h": 0.3, "Lc": 4, "clog": 0.2, "to": "x1", "gutter": { "Sx": 0.03, "SL": 0.01, "n": 0.015, "W": 2, "a": 0.05 } }),
            ),
            "ft",
        ),
        &json!({ "kind": "curb", "location": "sag", "L": 3, "W": 1.5, "Vo": 2, "open": 0.4, "h": 0.3, "Lc": 4, "clog": 0.2, "to": "x1", "gutter": { "Sx": 0.03, "SL": 0.01, "n": 0.015, "W": 2, "a": 0.05 } }),
        tol,
        "cleanInlet: the kept values",
    );
    let dm = json!({ "kind": "grate", "location": "grade", "L": 0.6, "W": 0.6, "Vo": 0.8, "open": 0.5, "h": 0.15, "Lc": 0.6, "clog": 0, "to": null, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } });
    near_same(&clean_inlet(Some(&json!({ "kind": "grate" })), "m"), &dm, tol, "cleanInlet: the m defaults, to null");
    assert_eq!(clean_inlet(Some(&json!({ "kind": "nope" })), "ft"), Value::Null, "not an inlet kind");
    assert_eq!(clean_inlet(None, "ft"), Value::Null, "cleanInlet(null)");
    assert_eq!(clean_inlet(Some(&json!("x")), "ft"), Value::Null, "cleanInlet of a string");
    let df = json!({ "kind": "grate", "location": "grade", "L": 2, "W": 2, "Vo": 2.5, "open": 0.5, "h": 0.5, "Lc": 2, "clog": 0, "to": null, "gutter": { "Sx": 0.02, "SL": 0.02, "n": 0.016, "W": 0, "a": 0 } });
    near_same(
        &clean_inlet(
            Some(
                &json!({ "kind": "grate", "L": 0.001, "W": 1000, "Vo": -1, "open": 2, "h": 0, "Lc": 0, "clog": 1, "to": 5, "location": "up", "gutter": { "Sx": 0, "SL": 5, "n": 9, "W": -1, "a": 0.05 } }),
            ),
            "ft",
        ),
        &df,
        tol,
        "cleanInlet: every bad value back to the defaults",
    );
    near_same(
        &clean_inlet(Some(&json!({ "kind": "grate", "gutter": { "W": 2, "a": 0 } })), "m"),
        &dm,
        tol,
        "a width without a depression is zero",
    );
    near_same(
        &clean_inlet(Some(&json!({ "kind": "grate", "gutter": { "W": 0, "a": 0.05 } })), "m"),
        &dm,
        tol,
        "a depression without a width is zero",
    );
    let mut m2 = dm.clone();
    m2["L"] = json!(0.3);
    m2["W"] = json!(0.3);
    near_same(&clean_inlet(Some(&json!({ "kind": "grate", "L": 0.3, "W": 0.3 })), "m"), &m2, tol, "cleanInlet: the lengths kept");
}
