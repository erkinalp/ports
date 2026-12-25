//! hatch-gradient.js against its JavaScript. `tests/data/hatch_gradient_oracle.json` was made by running the 0.16.0 module
//! under node (a script calling cleanGradient, gradientFill, gradientBands, patchGradient, turnGradient, withGradient,
//! toRecord / fromRecord, fromDxfGroups, specToGradient / gradientToSpec ... on chosen and hostile inputs; the script is
//! `hg_oracle.mjs`, kept with the worker's scratch files). Numbers are compared to 1e-9.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_cad_geom::hatch_gradient::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs())), "{path}: {x} vs {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}: length");
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let mut kx: Vec<_> = x.keys().collect();
            let mut ky: Vec<_> = y.keys().collect();
            kx.sort();
            ky.sort();
            assert_eq!(kx, ky, "{path}: keys");
            for k in x.keys() {
                same(&x[k], &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn loops(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().unwrap().iter().map(|l| l.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()).collect()
}
fn gv(g: &Option<Gradient>) -> Value {
    g.as_ref().map_or(Value::Null, to_value)
}
fn stops_v(s: &[Stop]) -> Value {
    Value::Array(s.iter().map(|x| if let Some(o) = x.opacity { json!([x.at, x.color, o]) } else { json!([x.at, x.color]) }).collect())
}
fn fill_v(f: &Fill) -> Value {
    let mut o = match f.kind {
        FillKind::Linear { x0, y0, x1, y1 } => json!({"kind": "linear", "x0": x0, "y0": y0, "x1": x1, "y1": y1}),
        FillKind::Radial { cx, cy, fx, fy, r0, r1 } => {
            let mut m = json!({"kind": "radial", "cx": cx, "cy": cy, "r0": r0, "r1": r1});
            if let (Some(fx), Some(fy)) = (fx, fy) {
                m["fx"] = json!(fx);
                m["fy"] = json!(fy);
            }
            m
        }
    };
    o["stops"] = stops_v(&f.stops);
    if !f.loops.is_empty() {
        o["loops"] = json!(f.loops);
    }
    o
}
fn gp(v: &Value) -> Option<Gradient> {
    if v.is_null() { None } else { clean_gradient(v) }
}
fn patch_of(p: &Value) -> GradPatch {
    GradPatch {
        n: p["n"].as_str().map(String::from),
        a: p["a"].as_f64(),
        c: p["c"].as_u64().map(|x| x as u8),
        o: p["o"].as_u64().map(|x| x as u8),
        t: p["t"].as_f64(),
        c1: p["c1"].as_str().map(String::from),
        c2: p["c2"].as_str().map(String::from),
    }
}
fn oracle() -> Value {
    serde_json::from_str(include_str!("data/hatch_gradient_oracle.json")).unwrap()
}

#[test]
fn colours() {
    let o = oracle();
    for (i, e) in o["aci"].as_array().unwrap().iter().enumerate() {
        assert_eq!(parse_grad_color(&i.to_string()).map_or(Value::Null, Value::String), *e, "aci {i}");
    }
    for p in o["colors"].as_array().unwrap() {
        let s = p[0].as_str().unwrap();
        assert_eq!(parse_grad_color(s).map_or(Value::Null, Value::String), p[1], "color {s:?}");
    }
    for p in o["colorsOf"].as_array().unwrap() {
        let g = clean_gradient(&oracle()["fills"].as_array().unwrap().iter().find(|f| f["g"] == p[0]).unwrap()["gj"]).unwrap();
        same(&json!(gradient_colors(&g)), &p[1], "gradientColors");
    }
    for p in o["alpha"].as_array().unwrap() {
        assert_eq!(with_alpha(p[0].as_str().unwrap(), p[1].as_f64().unwrap()), p[2].as_str().unwrap());
    }
}

#[test]
fn cleaning() {
    for c in oracle()["clean"].as_array().unwrap() {
        let g = clean_gradient(&c[0]);
        same(&gv(&g), &c[1], "clean");
        if let Some(g) = g {
            assert_eq!(to_json(&g), c[2].as_str().unwrap(), "stringify");
        }
    }
}

#[test]
fn pictures() {
    let o = oracle();
    for (i, c) in o["fills"].as_array().unwrap().iter().enumerate() {
        let g = gp(&c["gj"]).unwrap();
        let m = c["m"].as_array().map(|a| {
            let v: Vec<f64> = a.iter().map(|x| x.as_f64().unwrap()).collect();
            [v[0], v[1], v[2], v[3], v[4], v[5]]
        });
        let f = gradient_fill(&loops(&c["loops"]), &g, m);
        let name = format!("fill {i} {}", c["g"]);
        let mut want = c["fill"].clone();
        if want.is_object() {
            let mut w = want.as_object().unwrap().clone();
            w.retain(|_, v| !v.is_null());
            want = Value::Object(w);
        }
        same(&f.as_ref().map_or(Value::Null, fill_v), &want, &name);
        let Some(f) = f else { continue };
        if !c["bands"].is_null() {
            let b = gradient_bands(&f, 5);
            let got: Vec<Value> = b.iter().map(|x| json!({"color": x.color, "loops": x.loops})).collect();
            same(&Value::Array(got), &c["bands"], &format!("bands {name}"));
        }
        let mut sh = c["shifted"].as_object().unwrap().clone();
        sh.retain(|_, v| !v.is_null());
        sh.remove("loops");
        let mut got = fill_v(&shift_fill(&f, 1.5, -2.0));
        got.as_object_mut().unwrap().remove("loops");
        same(&got, &Value::Object(sh), &format!("shift {name}"));
    }
    let g = gp(&o["fills"][0]["gj"]).unwrap();
    let f = gradient_fill(
        &[vec![0.0, 0.0, 10.0, 0.0, 10.0, 6.0, 0.0, 6.0]],
        &gp(&json!({"n": "SPHERICAL", "c1": "#ff0000", "c2": "#0000ff"})).unwrap(),
        None,
    )
    .unwrap();
    let b = gradient_bands(&f, 48);
    assert_eq!(format!("{}:{}:{}", b.len(), b[0].color, b[b.len() - 1].color), o["fills48"].as_str().unwrap());
    // a degenerate shape has no fill
    assert!(gradient_fill(&[vec![1.0; 6]], &g, None).is_none());
    assert!(gradient_fill(&[], &g, None).is_none());
    for c in o["colorAt"].as_array().unwrap() {
        let st: Vec<Stop> = c[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| Stop { at: x[0].as_f64().unwrap(), color: x[1].as_str().unwrap().into(), opacity: None })
            .collect();
        for (t, w) in [-1.0, 0.0, 0.1, 0.2, 0.25, 0.5, 0.99, 1.0, 2.0].iter().zip(c[1].as_array().unwrap()) {
            assert_eq!(color_at(&st, *t), w.as_str().unwrap(), "colorAt {t}");
        }
    }
}

#[test]
fn editing() {
    let o = oracle();
    for c in o["patch"].as_array().unwrap() {
        let g = gp(&c["gj"]).unwrap();
        same(&to_value(&patch_gradient(&g, &patch_of(&c["p"]))), &c["out"], &format!("patch {} {}", c["g"], c["p"]));
    }
    for c in o["turn"].as_array().unwrap() {
        let g = gp(&c["gj"]).unwrap();
        for r in c["r"].as_array().unwrap() {
            let t = turn_gradient(&g, r["rot"].as_f64().unwrap(), r["flip"].as_bool().unwrap());
            same(&to_value(&t), &serde_json::from_str::<Value>(r["out"].as_str().unwrap()).unwrap(), &format!("turn {}", c["g"]));
        }
    }
    for c in o["rows"].as_array().unwrap() {
        let mut xd = vec![("OTHER".to_string(), vec![(1000, "x".to_string())])];
        let color = with_gradient(&mut xd, Some(&c["gj"])).unwrap();
        assert_eq!(color, c["color"].as_str().unwrap());
        let rows: Vec<Value> = xd[1].1.iter().map(|(a, b)| json!([a, b])).collect();
        assert_eq!(Value::Array(rows), c["rows"], "rows {}", c["g"]);
        assert_eq!(with_gradient(&mut xd, None), None);
        assert_eq!(xd.len(), 1);
    }
    let l = &o["rowsLong"];
    let g = gp(&l["gj"]).unwrap();
    let rows = gradient_rows(&g);
    assert!(rows.len() > 1);
    assert_eq!(Value::Array(rows.iter().map(|(a, b)| json!([a, b])).collect()), l["rows"]);
    same(&gv(&grad_of(Some(&rows))), &l["back"], "gradOf");
    assert!(is_gradient(Some(&rows)));
    assert!(grad_of(None).is_none());
    assert!(grad_of(Some(&[(1000, "{not json".to_string())])).is_none());
    assert!(grad_of(Some(&[(1000, "{\"n\":\"LINEAR\"}".to_string())])).is_none());
    let k = o["keeps"].as_array().unwrap();
    let by = |n: &str| gp(&o["fills"].as_array().unwrap().iter().find(|f| f["g"] == n).unwrap()["gj"]).unwrap();
    let two = clean_gradient(&json!({"n": "LINEAR", "c1": "#ff0000", "c2": "#0000ff"}));
    assert_eq!(keeps_stops(Some(&by("s3")), Some(&by("lin"))), k[0]);
    assert_eq!(keeps_stops(Some(&by("s3")), two.as_ref()), k[1]);
    assert_eq!(keeps_stops(Some(&by("lin")), Some(&by("lin"))), k[2]);
    for (g, w) in [by("s3"), by("lin")].iter().zip(o["stopsOf"].as_array().unwrap()) {
        same(&stops_of(g).unwrap_or(Value::Null), w, "stopsOf");
    }
}

#[test]
fn files_and_specs() {
    let o = oracle();
    for c in o["rec"].as_array().unwrap() {
        let r = to_record(&gp(&c["gj"]).unwrap());
        let want = &c["rec"];
        assert_eq!(r.name, want["name"].as_str().unwrap());
        same(&json!([r.angle, r.shift, r.tint]), &json!([want["angle"], want["shift"], want["tint"]]), "record");
        assert_eq!(r.single, want["single"].as_bool().unwrap());
        assert_eq!(r.colors[1].1 as u64, want["colors"][1]["rgb"].as_u64().unwrap());
        assert_eq!(r.colors[0].1 as u64, want["colors"][0]["rgb"].as_u64().unwrap());
    }
    for c in o["fromRec"].as_array().unwrap() {
        same(&gv(&from_record(&c[0])), &c[1], &format!("fromRecord {}", c[0]));
    }
    for c in o["dxf"].as_array().unwrap() {
        let pairs: Vec<(i64, String)> =
            c[0].as_array().unwrap().iter().map(|p| (p[0].as_i64().unwrap(), p[1].as_str().unwrap().to_string())).collect();
        same(&gv(&from_dxf_groups(&pairs)), &c[1], &format!("fromDxfGroups {}", c[0]));
    }
    let sq = vec![vec![0.0, 0.0, 10.0, 0.0, 10.0, 6.0, 0.0, 6.0]];
    for c in o["specs"].as_array().unwrap() {
        match spec_to_gradient(&c["spec"], Some(&sq)) {
            Ok(g) => {
                assert!(c["err"].is_null(), "{}", c["spec"]);
                same(&to_value(&g), &c["out"], &format!("spec {}", c["spec"]));
                same(&gradient_to_spec(&g, Some(&sq)), &c["back"], "toSpec");
            }
            Err(e) => assert_eq!(Some(e.as_str()), c["err"].as_str(), "{}", c["spec"]),
        }
    }
    let e = spec_to_gradient(
        &json!({"stops": [{"at": 0, "color": "#fff"}, {"at": 1, "color": "#000"}], "start": {"x": 1, "y": 1}, "end": {"x": 2, "y": 2}}),
        None,
    )
    .unwrap_err();
    assert_eq!(Some(e.as_str()), o["specsNoLoops"].as_str());
    for c in o["toSpecNamed"].as_array().unwrap() {
        let g = gp(&o["fills"].as_array().unwrap().iter().find(|f| f["g"] == c[0]).unwrap()["gj"]).unwrap();
        same(&gradient_to_spec(&g, Some(&sq)), &c[1], "toSpec named");
    }
}

#[test]
fn hostile() {
    // text that is not a colour, a huge angle, a thousand stops, a non-object
    assert_eq!(parse_grad_color(&"9".repeat(10_000)), None);
    assert_eq!(parse_grad_color("\u{0}"), None);
    assert!(clean_gradient(&json!("LINEAR")).is_none());
    assert!(clean_gradient(&json!({"s": vec![json!([0, "#fff"]); 1000]})).is_none());
    let g = clean_gradient(&json!({"n": "LINEAR", "c1": "#ff0000", "a": 1e308})).unwrap();
    let f = gradient_fill(&[vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0]], &g, None);
    let _ = f.map(|f| gradient_bands(&f, 3));
    let _ = gradient_fill(&[vec![f64::NAN, 0.0, 1.0, 1.0, 2.0, 0.0]], &g, None); // NaN points are skipped by the comparisons, as in JS
    // a single point, an odd count of numbers, an empty loop
    let _ = clip_half(&[1.0], 0.0, 0.0, 1.0, 0.0);
    assert!(clip_half(&[], 0.0, 0.0, 1.0, 0.0).is_empty());
    let cat = cc_cad::i18n::Catalog::new(&json!({"gradient.now.two": "{name} {angle} {centered} {c1} {c2} {tint}", "opt.yes": "Yes"}));
    assert_eq!(gradient_line(&cat, &Gradient::default()), "LINEAR 0 Yes #0000ff #ffff00 1");
}
