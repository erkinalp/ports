//! turnout.js (0.8 CV.1): the turnout plan, the crossover, the diverging speed, the curve allowance, the envelope at a
//! station and the polygon tests — against the reference JS imported in Node.

use cc_civil::turnout::{
    clashes, crossover, curve_allowance, diverging_speed, envelope_at, frog_angle, frog_number, min_spacing, overlap, pip, turnout,
};
use serde_json::{Value, json};

fn near(a: f64, b: f64, m: &str) {
    assert!((a - b).abs() <= 1e-12 * b.abs().max(1.0), "{m}: {a} vs {b}");
}

fn pt(v: &Value) -> (f64, f64) {
    (v["o"].as_f64().unwrap(), v["z"].as_f64().unwrap())
}

#[test]
fn the_turnout_plan_speed_envelope_and_polygons() {
    // ---- frogAngle / frogNumber
    near(frog_angle(9.0), 0.11099701049143366, "frogAngle(9)");
    near(frog_angle(12.0), 0.08328515819717684, "frogAngle(12)");
    near(frog_number(frog_angle(9.0)), 9.0, "frogNumber(frogAngle(9)) = 9");
    near(frog_number(0.2), 4.983322211629619, "frogNumber(0.2)");
    // ---- turnout: the default n = 9 (left), n = 12 right with step 0.5, an explicit switch angle, a heel spread
    let t1 = turnout(&json!({ "n": 9 }));
    assert_eq!(t1["ok"], json!(true));
    assert_eq!(t1["n"].as_f64(), Some(9.0));
    assert_eq!(t1["side"], json!("L"));
    assert_eq!(t1["gauge"].as_f64(), Some(1.435));
    assert_eq!(t1["centre"].as_array().map(|a| a.len()), Some(113));
    near(t1["theta"].as_f64().unwrap(), 0.11099701049143366, "t1 theta");
    near(t1["beta"].as_f64().unwrap(), 0.0143, "t1 beta (the default switch angle)");
    near(t1["R"].as_f64().unwrap(), 222.71338619482304, "t1 R");
    near(t1["lead"].as_f64().unwrap(), 27.584473906584083, "t1 lead");
    near(t1["tfp"]["x"].as_f64().unwrap(), 27.584473906584087, "t1 tfp x");
    near(t1["tfp"]["y"].as_f64().unwrap(), 1.435, "t1 tfp y = the gauge off the straight");
    near(t1["heel"]["x"].as_f64().unwrap(), 6.099376316128201, "t1 heel x");
    near(t1["heel"]["y"].as_f64().unwrap(), 0.08722702708661337, "t1 heel y");
    near(t1["length"].as_f64().unwrap(), 27.63571864146352, "t1 length = switch + arc");
    near(t1["centre"][1]["x"].as_f64().unwrap(), 0.24397505264512806, "t1 centre[1] x");
    near(t1["centre"][1]["y"].as_f64().unwrap(), 0.003489081083464535, "t1 centre[1] y");
    near(t1["centre"][26]["x"].as_f64().unwrap(), 6.346885984963967, "t1 centre[26] x");
    near(t1["centre"][26]["y"].as_f64().unwrap(), 0.09090423440064323, "t1 centre[26] y");
    near(t1["centre"][112]["x"].as_f64().unwrap(), 27.584473906584087, "t1 centre[last] is the tfp");
    assert_eq!(t1["problems"], json!([]));
    let t2 = turnout(&json!({ "n": 12, "side": "R", "gauge": 1.435, "switchLength": 6.1, "step": 0.5 }));
    assert_eq!(t2["ok"], json!(true));
    assert_eq!(t2["side"], json!("R"));
    assert_eq!(t2["centre"].as_array().map(|a| a.len()), Some(70));
    near(t2["beta"].as_f64().unwrap(), 0.0143, "t2 beta");
    near(t2["R"].as_f64().unwrap(), 400.65056443704043, "t2 R");
    near(t2["lead"].as_f64().unwrap(), 33.699951510307535, "t2 lead");
    near(t2["tfp"]["y"].as_f64().unwrap(), -1.435, "t2 tfp y (right)");
    near(t2["heel"]["y"].as_f64().unwrap(), -0.08722702708661337, "t2 heel y (right)");
    near(t2["length"].as_f64().unwrap(), 33.73894256947743, "t2 length");
    near(t2["centre"][1]["x"].as_f64().unwrap(), 0.4691827935483232, "t2 centre[1] x");
    near(t2["centre"][1]["y"].as_f64().unwrap(), -0.006709771314354875, "t2 centre[1] y");
    let t3 = turnout(&json!({ "n": 9, "switchAngle": 0.02, "side": "L" }));
    near(t3["beta"].as_f64().unwrap(), 0.02, "t3 beta = the given switch angle");
    near(t3["R"].as_f64().unwrap(), 220.5308348682321, "t3 R");
    near(t3["lead"].as_f64().unwrap(), 26.116488317784196, "t3 lead");
    near(t3["heel"]["y"].as_f64().unwrap(), 0.12199186682933179, "t3 heel y");
    assert_eq!(t3["centre"].as_array().map(|a| a.len()), Some(107));
    let t4 = turnout(&json!({ "n": 9, "heelSpread": 0.1 }));
    near(t4["beta"].as_f64().unwrap(), 0.016394176987614664, "t4 beta = asin(heelSpread / switchLength)");
    near(t4["R"].as_f64().unwrap(), 221.78052018308745, "t4 R");
    near(t4["heel"]["y"].as_f64().unwrap(), 0.1, "t4 heel y = the heel spread");
    assert_eq!(t4["centre"].as_array().map(|a| a.len()), Some(110));
    // the geometry check: a frog number too large (the switch angle beyond the frog angle)
    let t5 = turnout(&json!({ "n": 200, "gauge": 1.0, "switchLength": 6.1 }));
    assert_eq!(t5["ok"], json!(false));
    assert_eq!(t5["problems"][0]["code"], json!("tur.geometry"));
    near(t5["problems"][0]["theta"].as_f64().unwrap(), 0.004999989583372395, "t5 theta");
    near(t5["problems"][0]["beta"].as_f64().unwrap(), 0.0143, "t5 beta");
    assert_eq!(t5.get("n"), None, "no turnout fields on a refused pair");
    // ---- crossover: enough room, then too little (the straight negative)
    let cx1 = crossover(&json!({ "n": 9, "spacing": 4.5 }));
    assert_eq!(cx1["ok"], json!(true));
    assert_eq!(cx1["turnout"]["ok"], json!(true));
    near(cx1["straight"].as_f64().unwrap(), 14.715277777777779, "cx1 straight");
    near(cx1["length"].as_f64().unwrap(), 69.79367003539039, "cx1 length");
    assert_eq!(cx1["spacing"].as_f64(), Some(4.5));
    assert_eq!(cx1["problems"], json!([]));
    let cx2 = crossover(&json!({ "n": 9, "spacing": 2.5 }));
    assert_eq!(cx2["ok"], json!(false));
    assert_eq!(cx2["turnout"]["ok"], json!(true), "the turnout itself still builds");
    near(cx2["straight"].as_f64().unwrap(), -3.340277777777779, "cx2 straight");
    near(cx2["length"].as_f64().unwrap(), 51.84922559094594, "cx2 length");
    assert_eq!(cx2["problems"][0]["code"], json!("tur.spacing"));
    near(cx2["problems"][0]["min"].as_f64().unwrap(), 2.87, "cx2 min = 2 x gauge");
    // ---- divergingSpeed
    near(diverging_speed(300.0, None), 50.42221732530215, "speed(300)");
    near(diverging_speed(300.0, Some(&json!({ "cant": 80, "deficiency": 50, "rail": 1500 }))), 57.4901730733175, "speed(300, 80/50)");
    near(diverging_speed(500.0, Some(&json!({ "cant": 0, "deficiency": 100, "rail": 1435 }))), 66.5527481978237, "speed(500, rail 1435)");
    // ---- curveAllowance
    let (inside, outside) = curve_allowance(500.0, 20.0, 14.0);
    near(inside, 0.049, "inside");
    near(outside, 0.051, "outside");
    // ---- envelopeAt: the box on a 500 m curve, right and left, straight, and with the low rail at 0
    let bx = json!([{ "o": -1.7, "z": 0.2 }, { "o": 1.7, "z": 0.2 }, { "o": 1.7, "z": 4.3 }, { "o": -1.7, "z": 4.3 }]);
    let env_r = envelope_at(&json!({ "outline": bx, "radius": 500, "cant": 80, "base": 1500, "length": 20, "bogie": 14, "curve": "R" }));
    let want_r = [
        (-1.7368464075314303, 0.3303820196624297),
        (1.7583145933965407, 0.14904868632909635),
        (1.9769812600632075, 4.243213422742238),
        (-1.5181797408647635, 4.4245467560755705),
    ];
    for (i, (o, z)) in want_r.iter().enumerate() {
        let g = pt(&env_r[i]);
        near(g.0, *o, &format!("envR[{i}].o"));
        near(g.1, *z, &format!("envR[{i}].z"));
    }
    let env_l = envelope_at(&json!({ "outline": bx, "radius": 500, "cant": 80, "base": 1500, "length": 20, "bogie": 14, "curve": "L" }));
    let want_l = [
        (-1.7583145933965407, 0.14904868632909635),
        (1.7368464075314303, 0.3303820196624297),
        (1.5181797408647635, 4.4245467560755705),
        (-1.9769812600632075, 4.243213422742238),
    ];
    for (i, (o, z)) in want_l.iter().enumerate() {
        let g = pt(&env_l[i]);
        near(g.0, *o, &format!("envL[{i}].o"));
        near(g.1, *z, &format!("envL[{i}].z"));
    }
    let env_i = envelope_at(&json!({ "outline": bx }));
    let want_i = [(-1.7000000000000002, 0.2), (1.7, 0.2), (1.7, 4.3), (-1.7000000000000002, 4.3)];
    for (i, (o, z)) in want_i.iter().enumerate() {
        let g = pt(&env_i[i]);
        near(g.0, *o, &format!("envI[{i}].o"));
        near(g.1, *z, &format!("envI[{i}].z"));
    }
    let env_low = envelope_at(
        &json!({ "outline": bx, "radius": 500, "cant": 80, "base": 1500, "length": 20, "bogie": 14, "curve": "R", "lowRail": 0 }),
    );
    let want_low = [
        (-1.7379138337973188, 0.2903820196624297),
        (1.757247167130652, 0.10904868632909634),
        (1.9759138337973188, 4.2032134227422375),
        (-1.519247167130652, 4.38454675607557),
    ];
    for (i, (o, z)) in want_low.iter().enumerate() {
        let g = pt(&env_low[i]);
        near(g.0, *o, &format!("envLow[{i}].o"));
        near(g.1, *z, &format!("envLow[{i}].z"));
    }
    // ---- the polygon tests
    let a: Vec<(f64, f64)> = vec![(-1.7, 0.2), (1.7, 0.2), (1.7, 4.3), (-1.7, 4.3)];
    let b: Vec<(f64, f64)> = a.iter().map(|p| (p.0 + 3.0, p.1)).collect();
    let far = vec![(10.0, 10.0), (11.0, 10.0), (11.0, 11.0)];
    assert!(pip((0.0, 2.0), &a), "the centre is inside the box");
    assert!(!pip((0.0, 5.0), &a), "above it is outside");
    assert!(overlap(&a, &a), "a polygon overlaps itself");
    assert!(overlap(&a, &b), "shifted 3 m: still overlapping");
    assert!(overlap(&a, &a.iter().map(|p| (p.0 + 3.39, p.1)).collect::<Vec<_>>()), "shifted 3.39 m: overlapping");
    let inner = vec![(-1.0, 1.0), (1.0, 1.0), (1.0, 2.0), (-1.0, 2.0)];
    assert!(overlap(&a, &inner), "an inner box overlaps the outer one");
    assert!(!overlap(&a, &a.iter().map(|p| (p.0 + 3.5, p.1)).collect::<Vec<_>>()), "shifted 3.5 m: clear");
    let oj = |ps: &[(f64, f64)]| -> Value { Value::Array(ps.iter().map(|p| json!({ "o": p.0, "z": p.1 })).collect()) };
    assert_eq!(
        clashes(&a, &json!([{ "pts": oj(&b) }, { "poly": oj(&a) }, { "pts": oj(&far) }])),
        vec![0, 1],
        "two of the three obstacles clash"
    );
    near(min_spacing(&a, &a, 20.0), 3.400000000000001, "the least spacing of a box against itself");
    assert!(min_spacing(&a, &a, 3.0).is_infinite(), "they still overlap at 3 m");
    let narrow = vec![(-1.0, 1.0), (1.0, 1.0), (1.0, 4.0), (-1.0, 4.0)];
    near(min_spacing(&a, &narrow, 10.0), 2.7000000000000006, "the box against the narrow tall one");
}
