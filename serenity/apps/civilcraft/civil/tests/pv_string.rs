//! pv/pv-string.js (0.8 EG.15): `vocAt` / `vmpAt`, `stringWindow` (the cold Voc, the MPPT range, the module bounds)
//! and `designStrings` (the string size, the strings over the MPPT inputs, the checks and problems).

use cc_civil::pv::{starter_inverter, starter_module};
use cc_civil::pv_string::{DEFAULT_STRING_LABEL, default_string, design_strings, string_window, vmp_at, voc_at};
use serde_json::{Value, json};

fn near(a: f64, b: f64, tol: f64, m: &str) {
    assert!((a - b).abs() <= tol, "{m}: {a} vs {b}");
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().expect("array").iter().map(|x| x.as_f64().expect("number")).collect()
}

#[test]
fn the_string_window_and_the_string_design() {
    let m = starter_module();
    let inv = starter_inverter();
    // the temperature-adjusted voltages
    near(voc_at(&m, -10.0), 54.351_000_000_000_006, 1e-9, "Voc at -10");
    near(vmp_at(&m, -10.0), 45.305, 1e-9, "Vmp at -10");
    near(vmp_at(&m, 70.0), 35.464_999_999_999_996, 1e-9, "Vmp at 70");
    assert_eq!(default_string()["label"], json!(DEFAULT_STRING_LABEL));
    assert_eq!(default_string()["tMin"].as_f64(), Some(-10.0));
    assert_eq!(default_string()["vSys"].as_f64(), Some(1000.0));
    // the default window: 11 modules at most (11 x 54.35 <= 600, 11 x 45.31 <= 500), at least 4 (4 x 35.46 >= 120)
    let w = string_window(&m, &inv, None);
    assert_eq!(w["vocCold"].as_f64(), Some(54.35));
    assert_eq!(w["vmpCold"].as_f64(), Some(45.31));
    assert_eq!(w["vmpHot"].as_f64(), Some(35.46));
    assert_eq!(w["vLimit"].as_f64(), Some(600.0));
    assert_eq!(w["nMax"].as_f64(), Some(11.0));
    assert_eq!(w["byVoc"].as_f64(), Some(11.0));
    assert_eq!(w["byMppt"].as_f64(), Some(11.0));
    assert_eq!(w["nMin"].as_f64(), Some(4.0));
    assert_eq!(w["O"]["label"], json!(DEFAULT_STRING_LABEL));
    // the cold Voc with the code's 1.25 factor: 8 modules (8 x 55.74 x 1.25 <= 600), MPPT max still allows 10
    let w2 = string_window(&m, &inv, Some(&json!({ "tMin": -20, "vocFactor": 1.25, "vSys": 1000, "tHot": 70 })));
    assert_eq!(w2["vocCold"].as_f64(), Some(55.74));
    assert_eq!(w2["vmpCold"].as_f64(), Some(46.54));
    assert_eq!(w2["vmpHot"].as_f64(), Some(35.46));
    assert_eq!(w2["vLimit"].as_f64(), Some(600.0));
    assert_eq!(w2["nMax"].as_f64(), Some(8.0));
    assert_eq!(w2["byVoc"].as_f64(), Some(8.0));
    assert_eq!(w2["byMppt"].as_f64(), Some(10.0));
    assert_eq!(w2["nMin"].as_f64(), Some(4.0));
    assert_eq!(w2["O"]["vocFactor"].as_f64(), Some(1.25));
    // 24 modules on one 5 kW inverter: 8 a string, 3 strings, 1 a string on each MPPT (idcMax 13 / imp 9.76 = 1)
    let d1 = design_strings(&json!({ "modules": 24, "module": m, "inverter": inv }));
    assert_eq!(d1["ok"], json!(false));
    assert_eq!(d1["n"].as_f64(), Some(8.0));
    assert_eq!(d1["count"].as_f64(), Some(3.0));
    assert_eq!(d1["leftover"].as_f64(), Some(0.0));
    assert_eq!(d1["mppts"].as_f64(), Some(2.0));
    assert_eq!(d1["mpptsUsed"].as_f64(), Some(2.0));
    assert_eq!(nums(&d1["stringsPerMppt"]), vec![2.0, 1.0]);
    assert_eq!(d1["perMppt"].as_f64(), Some(1.0));
    assert_eq!(d1["kwp"].as_f64(), Some(9.6));
    assert_eq!(d1["acKw"].as_f64(), Some(5.0));
    assert_eq!(d1["dcac"].as_f64(), Some(1.92));
    assert_eq!(d1["vocString"].as_f64(), Some(434.8));
    assert_eq!(d1["vmpHotString"].as_f64(), Some(283.68));
    assert_eq!(d1["vmpColdString"].as_f64(), Some(362.48));
    let keys: Vec<&str> = d1["checks"].as_array().unwrap().iter().map(|c| c["key"].as_str().unwrap()).collect();
    assert_eq!(keys, vec!["voc", "mpptMax", "mpptMin", "current", "inputs", "dcac"]);
    let oks: Vec<bool> = d1["checks"].as_array().unwrap().iter().map(|c| c["ok"].as_bool().unwrap()).collect();
    assert_eq!(oks, vec![true, true, true, true, false, false]);
    let codes: Vec<&str> = d1["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(codes, vec!["string.inputs", "string.dcac.high"]);
    assert_eq!(d1["problems"][0]["severity"], json!("error"));
    assert_eq!(d1["problems"][0]["vars"], json!({ "count": 3.0, "perMppt": 1.0, "mppts": 2.0 }));
    assert_eq!(d1["problems"][0]["req"], json!({ "op": "<=", "value": 2.0, "unit": "strings" }));
    assert_eq!(d1["problems"][0]["found"], json!({ "value": 3.0, "unit": "strings" }));
    assert_eq!(d1["problems"][1]["severity"], json!("warning"));
    assert_eq!(d1["problems"][1]["vars"], json!({ "ratio": 1.92, "max": 1.5 }));
    // 100 larger modules on 3 inverters with a -20 °C record low and 1.2 Voc factor: 5 a string, 20 strings
    let mf = json!({ "id": "mf", "wp": 450, "voc": 52.1, "vmp": 43.2, "betaVoc": -0.0027, "betaVmp": -0.0031, "isc": 11.2, "imp": 10.42, "noct": 44 });
    let d2 = design_strings(&json!({
        "modules": 100, "module": mf, "inverter": inv, "inverters": 3, "tMin": -20, "vocFactor": 1.2, "dcacMin": 0.9, "dcacMax": 1.4,
        "label": "mine"
    }));
    assert_eq!(d2["ok"], json!(false));
    assert_eq!(d2["n"].as_f64(), Some(5.0));
    assert_eq!(d2["count"].as_f64(), Some(20.0));
    assert_eq!(d2["leftover"].as_f64(), Some(0.0));
    assert_eq!(d2["mppts"].as_f64(), Some(6.0));
    assert_eq!(d2["mpptsUsed"].as_f64(), Some(6.0));
    assert_eq!(nums(&d2["stringsPerMppt"]), vec![4.0, 4.0, 3.0, 3.0, 3.0, 3.0]);
    assert_eq!(d2["perMppt"].as_f64(), Some(1.0));
    assert_eq!(d2["kwp"].as_f64(), Some(45.0));
    assert_eq!(d2["acKw"].as_f64(), Some(15.0));
    assert_eq!(d2["dcac"].as_f64(), Some(3.0));
    assert_eq!(d2["vocString"].as_f64(), Some(350.58));
    assert_eq!(d2["vmpHotString"].as_f64(), Some(185.85));
    assert_eq!(d2["vmpColdString"].as_f64(), Some(246.15));
    assert_eq!(d2["window"]["vocCold"].as_f64(), Some(58.43));
    assert_eq!(d2["window"]["vmpCold"].as_f64(), Some(49.23));
    assert_eq!(d2["window"]["vmpHot"].as_f64(), Some(37.17));
    assert_eq!(d2["window"]["vLimit"].as_f64(), Some(600.0));
    assert_eq!(d2["window"]["nMax"].as_f64(), Some(8.0));
    assert_eq!(d2["window"]["byVoc"].as_f64(), Some(8.0));
    assert_eq!(d2["window"]["byMppt"].as_f64(), Some(10.0));
    assert_eq!(d2["window"]["nMin"].as_f64(), Some(4.0));
    assert_eq!(d2["window"]["O"]["tMin"].as_f64(), Some(-20.0));
    assert_eq!(d2["window"]["O"]["vocFactor"].as_f64(), Some(1.2));
    assert_eq!(d2["window"]["O"]["dcacMin"].as_f64(), Some(0.9));
    assert_eq!(d2["window"]["O"]["dcacMax"].as_f64(), Some(1.4));
    assert_eq!(d2["window"]["O"]["label"], json!("mine"));
    assert_eq!(d2["inputs"]["label"], json!("mine"));
    let codes2: Vec<&str> = d2["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(codes2, vec!["string.inputs", "string.dcac.high"]);
    // an MPPT minimum above the window (400 V): the window error and the MPPT-min error and warning
    let d4 = design_strings(
        &json!({ "modules": 10, "module": m, "inverter": { "pacKw": 5, "vdcMax": 600, "mpptMin": 400, "mpptMax": 500, "mppts": 2, "idcMax": 13, "iscMax": 18, "eta": 0.97 } }),
    );
    assert_eq!(d4["ok"], json!(false));
    assert_eq!(d4["n"].as_f64(), Some(10.0));
    assert_eq!(d4["count"].as_f64(), Some(1.0));
    assert_eq!(d4["leftover"].as_f64(), Some(0.0));
    assert_eq!(d4["mppts"].as_f64(), Some(2.0));
    assert_eq!(d4["mpptsUsed"].as_f64(), Some(1.0));
    assert_eq!(nums(&d4["stringsPerMppt"]), vec![1.0]);
    assert_eq!(d4["perMppt"].as_f64(), Some(1.0));
    assert_eq!(d4["kwp"].as_f64(), Some(4.0));
    assert_eq!(d4["acKw"].as_f64(), Some(5.0));
    assert_eq!(d4["dcac"].as_f64(), Some(0.8));
    assert_eq!(d4["vocString"].as_f64(), Some(543.5));
    assert_eq!(d4["vmpHotString"].as_f64(), Some(354.6));
    assert_eq!(d4["vmpColdString"].as_f64(), Some(453.1));
    assert_eq!(d4["window"]["nMin"].as_f64(), Some(12.0));
    assert_eq!(d4["window"]["nMax"].as_f64(), Some(11.0));
    let c4: Vec<&str> = d4["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(c4, vec!["string.window", "string.mppt.low", "string.mppt.low", "string.dcac.low"]);
    let s4: Vec<&str> = d4["problems"].as_array().unwrap().iter().map(|p| p["severity"].as_str().unwrap()).collect();
    assert_eq!(s4, vec!["error", "error", "warning", "note"]);
    let ok4: Vec<bool> = d4["checks"].as_array().unwrap().iter().map(|c| c["ok"].as_bool().unwrap()).collect();
    assert_eq!(ok4, vec![true, true, false, true, true, false]);
    assert_eq!(d4["problems"][0]["vars"], json!({ "nMin": 12.0, "nMax": 11.0 }));
    assert_eq!(d4["problems"][1]["vars"], json!({ "n": 10.0, "nMin": 12.0 }));
    // a module current over the MPPT input limit: perMppt 0, the current error, the inputs check fails
    let d5 = design_strings(
        &json!({ "modules": 10, "module": { "wp": 400, "voc": 49.5, "vmp": 41.0, "betaVoc": -0.0028, "betaVmp": -0.003, "isc": 16, "imp": 15, "noct": 45 }, "inverter": inv }),
    );
    assert_eq!(d5["ok"], json!(false));
    assert_eq!(d5["n"].as_f64(), Some(10.0));
    assert_eq!(d5["count"].as_f64(), Some(1.0));
    assert_eq!(d5["perMppt"].as_f64(), Some(0.0));
    assert_eq!(nums(&d5["stringsPerMppt"]), vec![1.0]);
    let c5: Vec<&str> = d5["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(c5, vec!["string.current", "string.dcac.low"]);
    assert_eq!(d5["checks"][3]["key"], json!("current"));
    assert_eq!(d5["checks"][3]["value"].as_f64(), Some(15.0));
    assert_eq!(d5["checks"][3]["limit"].as_f64(), Some(13.0));
    assert_eq!(d5["checks"][3]["ok"], json!(false));
    let ok5: Vec<bool> = d5["checks"].as_array().unwrap().iter().map(|c| c["ok"].as_bool().unwrap()).collect();
    assert_eq!(ok5, vec![true, true, true, false, false, false]);
    // too few inverter inputs for the strings: 200 modules, 1 MPPT, 50 kW
    let d6 = design_strings(&json!({
        "modules": 200, "module": m, "inverter": { "pacKw": 50, "vdcMax": 600, "mpptMin": 120, "mpptMax": 500, "mppts": 1, "idcMax": 12, "iscMax": 12, "eta": 0.97 }
    }));
    assert_eq!(d6["ok"], json!(false));
    assert_eq!(d6["n"].as_f64(), Some(10.0));
    assert_eq!(d6["count"].as_f64(), Some(20.0));
    assert_eq!(d6["leftover"].as_f64(), Some(0.0));
    assert_eq!(d6["mppts"].as_f64(), Some(1.0));
    assert_eq!(d6["mpptsUsed"].as_f64(), Some(1.0));
    assert_eq!(nums(&d6["stringsPerMppt"]), vec![20.0]);
    assert_eq!(d6["kwp"].as_f64(), Some(80.0));
    assert_eq!(d6["acKw"].as_f64(), Some(50.0));
    assert_eq!(d6["dcac"].as_f64(), Some(1.6));
    let c6: Vec<&str> = d6["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(c6, vec!["string.inputs", "string.dcac.high"]);
    assert_eq!(d6["problems"][0]["vars"], json!({ "count": 20.0, "perMppt": 1.0, "mppts": 1.0 }));
    // 4 modules, 5 kW: the ratio is low but low is a note, so the design is ok
    let d8 = design_strings(&json!({ "modules": 4, "module": m, "inverter": inv }));
    assert_eq!(d8["ok"], json!(true));
    assert_eq!(d8["n"].as_f64(), Some(4.0));
    assert_eq!(d8["count"].as_f64(), Some(1.0));
    assert_eq!(d8["leftover"].as_f64(), Some(0.0));
    assert_eq!(d8["mppts"].as_f64(), Some(2.0));
    assert_eq!(d8["mpptsUsed"].as_f64(), Some(1.0));
    assert_eq!(nums(&d8["stringsPerMppt"]), vec![1.0]);
    assert_eq!(d8["kwp"].as_f64(), Some(1.6));
    assert_eq!(d8["dcac"].as_f64(), Some(0.32));
    assert_eq!(d8["vocString"].as_f64(), Some(217.4));
    assert_eq!(d8["vmpHotString"].as_f64(), Some(141.84));
    assert_eq!(d8["vmpColdString"].as_f64(), Some(181.24));
    let c8: Vec<&str> = d8["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(c8, vec!["string.dcac.low"]);
    assert_eq!(d8["problems"][0]["severity"], json!("note"));
    // a module whose cold Voc alone breaks the limit: no string fits, refused before any design
    let big = {
        let mut x = m.clone();
        x["voc"] = json!(700);
        x
    };
    let d9 = design_strings(&json!({ "modules": 10, "module": big, "inverter": inv }));
    assert_eq!(d9["ok"], json!(false));
    assert_eq!(d9["n"].as_f64(), Some(0.0));
    assert_eq!(d9["count"].as_f64(), Some(0.0));
    assert_eq!(d9["leftover"].as_f64(), Some(10.0));
    assert!(d9["checks"].as_array().unwrap().is_empty());
    assert_eq!(d9["problems"].as_array().unwrap().len(), 1);
    assert_eq!(d9["problems"][0]["code"], json!("string.voc"));
    assert_eq!(d9["problems"][0]["severity"], json!("error"));
    assert_eq!(d9["problems"][0]["vars"], json!({ "vocCold": 768.6, "limit": 600.0 }));
    assert_eq!(d9["problems"][0]["req"], json!({ "op": "<=", "value": 600.0, "unit": "V" }));
    assert_eq!(d9["problems"][0]["found"], json!({ "value": 768.6, "unit": "V" }));
    assert!(d9.get("mppts").is_none(), "the early refusal has no strings");
}
