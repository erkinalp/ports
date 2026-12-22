//! water.js (C12): water mains — the model cleaner, the pump curve, Hazen–Williams and the global gradient solver
//! (one pipe, a ring, a two-loop network, pumps, valves, untrusted input and the 600-node grid) — against the
//! reference JS in Node.

use cc_civil::project::js_stringify;
use cc_civil::water::{
    KPA_PER_M, LIMITS_NODES, PSI_PER_FT, clean_water, defaults, empty_water, extended, fire_flow, hw_loss, limits, pump_curve, read_inp,
    solve, write_inp,
};
use serde_json::{Value, json};

fn pj(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn near_same(got: &Value, want: &Value, tol: f64, path: &str) {
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (x, y) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!((x - y).abs() <= tol * y.abs().max(1.0), "{path}: {x} vs {y}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: length {} vs {}", a.len(), b.len());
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

fn same(got: &Value, want: &Value, m: &str) {
    assert_eq!(js_stringify(got), js_stringify(want), "{m}");
}

fn node(id: &str, x: f64, y: f64, z: f64, demand: f64, kind: &str, extra: Value) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(id));
    m.insert("x".into(), json!(x));
    m.insert("y".into(), json!(y));
    m.insert("z".into(), json!(z));
    m.insert("demand".into(), json!(demand));
    m.insert("kind".into(), json!(kind));
    if let Some(o) = extra.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

fn pipe(id: &str, a: &str, b: &str, length: Option<f64>, d: f64, c: f64, extra: Value) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(id));
    m.insert("a".into(), json!(a));
    m.insert("b".into(), json!(b));
    m.insert(
        "length".into(),
        match length {
            Some(l) => json!(l),
            None => Value::Null,
        },
    );
    m.insert("d".into(), json!(d));
    m.insert("c".into(), json!(c));
    m.insert("kind".into(), json!("pipe"));
    if let Some(o) = extra.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

fn net(nodes: Vec<Value>, pipes: Vec<Value>) -> Value {
    json!({ "nodes": nodes, "pipes": pipes })
}

const WANT_ONE_FT: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"R":{"head":100,"pressure":null,"demand":0,"kind":"reservoir","z":100,"inflow":-448.83120000000525},"J":{"head":99.42496843868676,"pressure":43.103408292318555,"demand":448.8312,"kind":"junction","z":0}},"pipes":{"P":{"q":448.83120000000525,"v":1.273239705807125,"hl":0.5750315613132296,"hl1000":0.5750315613132296,"status":"open","kind":"pipe"}},"problems":[],"totals":{"demand":448.8312,"supplied":448.83120000000525},"units":"ft"}"#;
const WANT_ONE_M: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"R":{"head":30.48,"pressure":null,"demand":0,"kind":"reservoir","z":30.48,"inflow":-28.316800000000487},"J":{"head":30.30473095526442,"pressure":297.1878898224438,"demand":28.3168,"kind":"junction","z":0}},"pipes":{"P":{"q":28.316800000000487,"v":0.3880827746902284,"hl":0.17526904473557892,"hl1000":0.5750296743293272,"status":"open","kind":"pipe"}},"problems":[],"totals":{"demand":28.3168,"supplied":28.316800000000487},"units":"m"}"#;
const WANT_RING: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"R":{"head":120,"pressure":null,"demand":0,"kind":"reservoir","z":50,"inflow":-300.0000000000348},"A":{"head":119.80348170800428,"pressure":51.93804401442597,"demand":0,"kind":"junction","z":0},"B":{"head":119.53129592740628,"pressure":51.82004412952066,"demand":0,"kind":"junction","z":0},"C":{"head":119.25911014680831,"pressure":51.702044244615365,"demand":300,"kind":"junction","z":0},"D":{"head":119.53129592740628,"pressure":51.82004412952066,"demand":0,"kind":"junction","z":0}},"pipes":{"RA":{"q":300.0000000000348,"v":1.914833018337181,"hl":0.19651829199570858,"hl1000":1.9651829199570858,"status":"open","kind":"pipe"},"AB":{"q":150.00000000001663,"v":0.9574165091685856,"hl":0.27218578059800996,"hl1000":0.5443715611960199,"status":"open","kind":"pipe"},"BC":{"q":150.00000000000273,"v":0.9574165091684969,"hl":0.27218578059796333,"hl1000":0.5443715611959267,"status":"open","kind":"pipe"},"AD":{"q":150.00000000001663,"v":0.9574165091685856,"hl":0.27218578059800996,"hl1000":0.5443715611960199,"status":"open","kind":"pipe"},"DC":{"q":150.00000000000273,"v":0.9574165091684969,"hl":0.27218578059796333,"hl1000":0.5443715611959267,"status":"open","kind":"pipe"}},"problems":[],"totals":{"demand":300,"supplied":300.0000000000348},"units":"ft"}"#;
const WANT_LOOP: &str = r#"{"ok":true,"converged":true,"iterations":5,"nodes":{"R":{"head":160,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-1000.000000000014},"1":{"head":159.85516726739766,"pressure":64.9662610999331,"demand":100,"kind":"junction","z":10},"2":{"head":158.30728373052057,"pressure":59.959941793841395,"demand":250.00000000000003,"kind":"junction","z":20},"3":{"head":157.87217463246483,"pressure":66.27421525188858,"demand":150,"kind":"junction","z":5},"4":{"head":159.22072623539808,"pressure":62.52357878265341,"demand":120,"kind":"junction","z":15},"5":{"head":158.15547179135172,"pressure":63.36234321928933,"demand":300,"kind":"junction","z":12},"6":{"head":157.8769328062116,"pressure":64.9756970486785,"demand":80,"kind":"junction","z":8}},"pipes":{"a":{"q":1000.000000000014,"v":1.5956941819474881,"hl":0.14483273260232857,"hl1000":0.7241636630116428,"status":"open","kind":"pipe"},"b":{"q":528.7748151719745,"v":2.160033014093482,"hl":1.5478835368770922,"hl1000":2.579805894795154,"status":"open","kind":"pipe"},"c":{"q":134.71015272690298,"v":0.8598248278222945,"hl":0.43510909805575176,"hl1000":0.7251818300929196,"status":"open","kind":"pipe"},"d":{"q":371.22518482797534,"v":1.5164463811132745,"hl":0.6344410319995979,"hl1000":1.05740171999933,"status":"open","kind":"pipe"},"e":{"q":144.06466244505648,"v":0.5885008478407736,"hl":0.15181193916886349,"hl1000":0.2530198986147725,"status":"open","kind":"pipe"},"f":{"q":-15.289847273129723,"v":0.0975916813463937,"hl":-0.004758173746804065,"hl1000":0.007930289578006774,"status":"open","kind":"pipe"},"g":{"q":251.22518482798185,"v":1.6035142631547497,"hl":1.0652544440463578,"hl1000":1.7754240734105964,"status":"open","kind":"pipe"},"h":{"q":95.28984727306339,"v":0.6082138195691594,"hl":0.2785389851400842,"hl1000":0.4642316419001403,"status":"open","kind":"pipe"}},"problems":[],"totals":{"demand":1000,"supplied":1000.000000000014},"units":"ft"}"#;
const WANT_PUMP_CURVE: &str = r#"[{"h0":120,"r":0.00019051301893678002,"n":1.8073549220576042},{"h0":106.6672,"r":0.00010668314632710552,"n":1.9999783598448884},null,{"h0":100,"r":0.0007902498871158238,"n":1.584962500721156},{"h0":90,"r":0.004251222209450676,"n":1.3219280948873624},null]"#;
const WANT_PUMP: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"R":{"head":10,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-400.0000000000008},"A":{"head":120.38895541590023,"pressure":47.856592674588974,"demand":0,"kind":"junction","z":10},"J":{"head":79.60518608331795,"pressure":8.49937750714258,"demand":400,"kind":"junction","z":60}},"pipes":{"PU":{"q":400.0000000000008,"v":null,"hl":-110.38895541590023,"hl1000":null,"status":"open","kind":"pump"},"P":{"q":400.00000000000006,"v":4.5388634508727925,"hl":40.78376933258228,"hl1000":13.594589777527426,"status":"open","kind":"pipe"}},"problems":[{"code":"lowp","id":"J","value":8.49937750714258,"limit":20}],"totals":{"demand":400,"supplied":400.0000000000008},"units":"ft"}"#;
const WANT_PUMP2: &str = r#"{"ok":true,"converged":true,"iterations":6,"nodes":{"R":{"head":0,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-789.3818746475425},"A":{"head":87.16395437119965,"pressure":37.78792764668307,"demand":0,"kind":"junction","z":0},"T":{"head":40,"pressure":null,"demand":0,"kind":"reservoir","z":40,"inflow":789.3818746475421}},"pipes":{"PU":{"q":789.3818746475425,"v":null,"hl":-87.16395437119965,"hl1000":null,"status":"open","kind":"pump"},"P":{"q":789.3818746475421,"v":5.038448258839467,"hl":47.16395437119966,"hl1000":11.790988592799915,"status":"open","kind":"pipe"}},"problems":[],"totals":{"demand":0,"supplied":789.3818746475425},"units":"ft"}"#;
const WANT_PUMP_OFF: &str = r#"{"ok":false,"converged":false,"iterations":301,"nodes":{"R":{"head":0,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":0},"A":{"head":39.99999999808699,"pressure":17.341079999170656,"demand":0,"kind":"junction","z":0},"T":{"head":40,"pressure":null,"demand":0,"kind":"reservoir","z":40,"inflow":-0.0019324750392144153}},"pipes":{"PU":{"q":0,"v":null,"hl":-39.99999999808699,"hl1000":null,"status":"closed","kind":"pump"},"P":{"q":-0.0019324750392144153,"v":1.2334556707332574e-05,"hl":-1.9130104324785216e-09,"hl1000":4.782526081196304e-10,"status":"open","kind":"pipe"}},"problems":[{"code":"noconverge","iterations":301},{"code":"lowp","id":"A","value":17.341079999170656,"limit":20}],"totals":{"demand":0,"supplied":0.0019324750392144153},"units":"ft"}"#;
const WANT_PRV: &str = r#"{"ok":true,"converged":true,"iterations":3,"nodes":{"R":{"head":300,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-200.00000000016215},"A":{"head":299.9687224090406,"pressure":130.04454031982414,"demand":0,"kind":"junction","z":0},"B":{"head":92.26645629914631,"pressure":40,"demand":200,"kind":"junction","z":0}},"pipes":{"P1":{"q":200.00000000016215,"v":0.8169954211577649,"hl":0.031277590959403474,"hl1000":0.31277590959403473,"status":"open","kind":"pipe"},"V":{"q":200,"v":1.2765553455579728,"hl":207.70226610989425,"hl1000":null,"status":"active","kind":"prv"}},"problems":[{"code":"highp","id":"A","value":130.04454031982414,"limit":100}],"totals":{"demand":200,"supplied":200.00000000016215},"units":"ft"}"#;
const WANT_WEAK: &str = r#"{"ok":true,"converged":true,"iterations":3,"nodes":{"R":{"head":60,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-200.0000000000012},"A":{"head":59.96872240904064,"pressure":25.99806031982416,"demand":0,"kind":"junction","z":0},"B":{"head":59.505006523874805,"pressure":25.797026963275872,"demand":200,"kind":"junction","z":0}},"pipes":{"P1":{"q":200.0000000000012,"v":0.8169954211571073,"hl":0.031277590959356845,"hl1000":0.31277590959356844,"status":"open","kind":"pipe"},"V":{"q":199.99999999999818,"v":1.276555345557961,"hl":0.4637158851658352,"hl1000":null,"status":"open","kind":"prv"}},"problems":[],"totals":{"demand":200,"supplied":200.0000000000012},"units":"ft"}"#;
const WANT_CV: &str = r#"{"ok":true,"converged":true,"iterations":4,"nodes":{"H":{"head":100,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-49.99758269199778},"M":{"head":99.96442065217732,"pressure":43.33727539207648,"demand":50,"kind":"junction","z":0},"L":{"head":150,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":0}},"pipes":{"p1":{"q":49.99758269199778,"v":0.3191234072522327,"hl":0.03557934782267246,"hl1000":0.07115869564534492,"status":"open","kind":"pipe"},"p2":{"q":0,"v":0,"hl":-50.03557934782266,"hl1000":100.07115869564532,"status":"closed","kind":"pipe"}},"problems":[],"totals":{"demand":50,"supplied":49.99758269199778},"units":"ft"}"#;
const WANT_CV_OPEN: &str = r#"{"ok":true,"converged":true,"iterations":7,"nodes":{"H":{"head":100,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":1696.9785567302586},"M":{"head":124.32792286199735,"pressure":53.89951141459312,"demand":50,"kind":"junction","z":0},"L":{"head":150,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-1746.9785567302586}},"pipes":{"p1":{"q":-1696.9785567302586,"v":10.831435239456326,"hl":-24.32792286199735,"hl1000":48.6558457239947,"status":"open","kind":"pipe"},"p2":{"q":-1746.9785567302586,"v":11.15057407584582,"hl":-25.672077138002642,"hl1000":51.344154276005284,"status":"open","kind":"pipe"}},"problems":[{"code":"fast","id":"p1","value":10.831435239456326,"limit":10},{"code":"fast","id":"p2","value":11.15057407584582,"limit":10}],"totals":{"demand":50,"supplied":1746.9785567302586},"units":"ft"}"#;
const WANT_CLOSED: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"R":{"head":300,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":0},"A":{"head":null,"pressure":null,"demand":0,"kind":"junction","z":0},"B":{"head":92.26645629914631,"pressure":40,"demand":200,"kind":"junction","z":0}},"pipes":{"P1":{"q":0,"v":0,"hl":0,"hl1000":0,"status":"closed","kind":"pipe"},"V":{"q":200,"v":1.2765553455579728,"hl":207.73354370085366,"hl1000":null,"status":"active","kind":"prv"}},"problems":[{"code":"isolated","id":"A"}],"totals":{"demand":200,"supplied":0},"units":"ft"}"#;
const WANT_CLEAN_BAD: &str = r#"{"nodes":[{"id":"a","name":"","x":0,"y":0,"z":null,"demand":0,"kind":"junction"},{"id":"n","name":"","x":1,"y":1,"z":null,"demand":0,"kind":"junction"}],"pipes":[{"id":"ok","name":"","a":"a","b":"n","kind":"pipe","status":"open","length":null,"d":null,"c":200,"minor":0,"check":false}],"settings":{"minP":20,"maxP":100,"vMax":10,"c":200,"step":60,"duration":24,"pattern":[]}}"#;
const WANT_BAD_SOLVE: &str = r#"{"ok":true,"converged":true,"iterations":2,"nodes":{"a":{"head":null,"pressure":null,"demand":0,"kind":"junction","z":null},"n":{"head":null,"pressure":null,"demand":0,"kind":"junction","z":null}},"pipes":{"ok":{"q":0,"v":0,"hl":0,"hl1000":0,"status":"closed","kind":"pipe"}},"problems":[{"code":"noelev","id":"a"},{"code":"noelev","id":"n"},{"code":"nodiameter","id":"ok"},{"code":"isolated","id":"a"},{"code":"isolated","id":"n"}],"totals":{"demand":0,"supplied":0},"units":"ft"}"#;
const WANT_EMPTY: &str = r#"[{"nodes":[],"pipes":[],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}},{"ok":true,"converged":true,"iterations":2,"nodes":{},"pipes":{},"problems":[],"totals":{"demand":0,"supplied":0},"units":"ft"}]"#;
const WANT_TANKS: &str = r#"{"nodes":[{"id":"T","name":"","x":0,"y":0,"z":10,"demand":0,"kind":"tank","level":12,"minLevel":2,"maxLevel":12,"diameter":30},{"id":"T2","name":"","x":0,"y":0,"z":10,"demand":0,"kind":"tank","level":2,"minLevel":2,"maxLevel":3,"diameter":30},{"id":"R","name":"","x":0,"y":0,"z":5,"demand":0,"kind":"reservoir","head":25}],"pipes":[],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}}"#;
const WANT_GRID: &str = r#"{"ok":true,"converged":true,"iterations":5,"feed_q":3000.000000048796,"feed_hl":0.06627433049272959,"g0_0":{"head":249.93372566950725,"pressure":104.01774828832447,"demand":5,"kind":"junction","z":10},"g23_24":{"head":242.66759301759322,"pressure":100.86768359813813,"demand":5,"kind":"junction","z":10},"demand":3000,"supplied":3000.000000048796,"npipes":1152,"nnodes":601}"#;

#[test]
fn the_water_solver_cleaner_pump_curve_and_steady_states() {
    let tol = 1e-7;
    assert_eq!(PSI_PER_FT, 0.433527);
    assert_eq!(KPA_PER_M, 9.80665);
    same(&limits(), &json!({ "nodes": 5000, "pipes": 8000, "text": 120, "pattern": 1000, "curve": 3 }), "LIMITS");
    same(
        &defaults("m"),
        &json!({ "minP": 140, "maxP": 700, "vMax": 3.0, "c": 130, "step": 3600, "duration": 24, "pattern": [] }),
        "defaults m",
    );
    same(
        &defaults("ft"),
        &json!({ "minP": 20, "maxP": 100, "vMax": 10, "c": 130, "step": 3600, "duration": 24, "pattern": [] }),
        "defaults ft",
    );
    same(
        &empty_water("ft"),
        &json!({ "nodes": [], "pipes": [], "settings": { "minP": 20, "maxP": 100, "vMax": 10, "c": 130, "step": 3600, "duration": 24, "pattern": [] } }),
        "emptyWater",
    );
    assert!(
        (hw_loss(448.8312 * 6.30902e-5, 1000.0 * 0.3048, 12.0 * 0.0254, 130.0) / 0.3048 - 0.575031561313217).abs() < 1e-12,
        "hwLoss SI agrees with the 0.5746 ft"
    );
    // ---- one pipe: the EPANET 2.3 numbers, ft and m
    let cfs = 448.8312;
    let n1 = net(
        vec![node("R", 0.0, 0.0, 100.0, 0.0, "reservoir", json!({ "head": 100 })), node("J", 1000.0, 0.0, 0.0, cfs, "junction", json!({}))],
        vec![pipe("P", "R", "J", Some(1000.0), 12.0, 130.0, json!({}))],
    );
    let one = solve(&n1, "ft", &json!({}));
    near_same(&one, &pj(WANT_ONE_FT), tol, "one pipe ft");
    near_same(&one["pipes"]["P"]["hl"], &json!(0.5746), 0.002, "head loss over 1000 ft");
    near_same(&one["pipes"]["P"]["v"], &json!(1.2732), 0.001, "velocity");
    near_same(&one["nodes"]["J"]["head"], &json!(99.4254), 0.002, "head at the node");
    near_same(&one["nodes"]["J"]["pressure"], &json!(99.4254 * 0.433527), 0.01, "pressure in psi");
    let nm = net(
        vec![
            node("R", 0.0, 0.0, 30.48, 0.0, "reservoir", json!({ "head": 30.48 })),
            node("J", 304.8, 0.0, 0.0, 28.3168, "junction", json!({})),
        ],
        vec![pipe("P", "R", "J", Some(304.8), 304.8, 130.0, json!({}))],
    );
    let om = solve(&nm, "m", &json!({}));
    near_same(&om, &pj(WANT_ONE_M), tol, "one pipe m");
    near_same(&om["pipes"]["P"]["hl"], &json!(0.5746 * 0.3048), 0.002, "head loss in m");
    // ---- a ring of four equal pipes: the flow splits in half
    let ring = net(
        vec![
            node("R", -100.0, 0.0, 50.0, 0.0, "reservoir", json!({ "head": 120 })),
            node("A", 0.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("B", 0.0, 500.0, 0.0, 0.0, "junction", json!({})),
            node("C", 500.0, 500.0, 0.0, 300.0, "junction", json!({})),
            node("D", 500.0, 0.0, 0.0, 0.0, "junction", json!({})),
        ],
        vec![
            pipe("RA", "R", "A", Some(100.0), 8.0, 130.0, json!({})),
            pipe("AB", "A", "B", Some(500.0), 8.0, 130.0, json!({})),
            pipe("BC", "B", "C", Some(500.0), 8.0, 130.0, json!({})),
            pipe("AD", "A", "D", Some(500.0), 8.0, 130.0, json!({})),
            pipe("DC", "D", "C", Some(500.0), 8.0, 130.0, json!({})),
        ],
    );
    let rr = solve(&ring, "ft", &json!({}));
    near_same(&rr, &pj(WANT_RING), tol, "ring");
    near_same(&rr["pipes"]["RA"]["q"], &json!(300.0), 0.01, "feed carries 300");
    near_same(&rr["pipes"]["BC"]["q"], &json!(150.0), 0.01, "BC half");
    near_same(&rr["pipes"]["DC"]["q"], &json!(150.0), 0.01, "DC half");
    let k_loss = |q: f64, l: f64| hw_loss(q * 6.30902e-5, l * 0.3048, 8.0 * 0.0254, 130.0) / 0.3048;
    near_same(&rr["nodes"]["C"]["head"], &json!(120.0 - k_loss(300.0, 100.0) - 2.0 * k_loss(150.0, 500.0)), 0.002, "head at C by hand");
    // ---- a two-loop network: continuity and loop head loss
    let loopnet = net(
        vec![
            node("R", -200.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 160 })),
            node("1", 0.0, 0.0, 10.0, 100.0, "junction", json!({})),
            node("2", 600.0, 0.0, 20.0, 250.0, "junction", json!({})),
            node("3", 1200.0, 0.0, 5.0, 150.0, "junction", json!({})),
            node("4", 0.0, -600.0, 15.0, 120.0, "junction", json!({})),
            node("5", 600.0, -600.0, 12.0, 300.0, "junction", json!({})),
            node("6", 1200.0, -600.0, 8.0, 80.0, "junction", json!({})),
        ],
        vec![
            pipe("a", "R", "1", Some(200.0), 16.0, 120.0, json!({})),
            pipe("b", "1", "2", Some(600.0), 10.0, 110.0, json!({})),
            pipe("c", "2", "3", Some(600.0), 8.0, 100.0, json!({})),
            pipe("d", "1", "4", Some(600.0), 10.0, 125.0, json!({})),
            pipe("e", "2", "5", Some(600.0), 10.0, 105.0, json!({})),
            pipe("f", "3", "6", Some(600.0), 8.0, 130.0, json!({})),
            pipe("g", "4", "5", Some(600.0), 8.0, 115.0, json!({})),
            pipe("h", "5", "6", Some(600.0), 8.0, 90.0, json!({})),
        ],
    );
    let lt = solve(&loopnet, "ft", &json!({}));
    near_same(&lt, &pj(WANT_LOOP), tol, "two-loop");
    let hl = |id: &str| lt["pipes"][id]["hl"].as_f64().unwrap_or(f64::NAN);
    near_same(&json!(hl("b") + hl("e") - hl("d") - hl("g")), &json!(0.0), 1e-5, "loop 1-2-5-4");
    near_same(&json!(hl("c") + hl("f") - hl("e") - hl("h")), &json!(0.0), 1e-5, "loop 2-3-6-5");
    near_same(&lt["totals"]["demand"], &json!(1000.0), 1e-9, "demand total");
    near_same(&lt["nodes"]["R"]["inflow"], &json!(-1000.0), 1e-3, "reservoir gives all");
    // ---- pump curve and the pump against a system curve
    let curve = json!([[0, 120], [600, 100], [1200, 50]]);
    let pc = json!([
        pump_curve(Some(&curve)),
        pump_curve(Some(&json!([[500, 80]]))),
        pump_curve(Some(&json!([[1, 1], [2, 5], [3, 6]]))),
        pump_curve(Some(&json!([[0, 100], [600, 80], [1200, 40]]))),
        pump_curve(Some(&json!([[100, 90], [600, 70], [1200, 40]]))),
        pump_curve(Some(&json!([])))
    ]);
    near_same(&pc, &pj(WANT_PUMP_CURVE), 1e-9, "pumpCurve");
    let c = pump_curve(Some(&curve));
    let cn = c["n"].as_f64().unwrap();
    let at600 = c["h0"].as_f64().unwrap() - c["r"].as_f64().unwrap() * 600f64.powf(cn);
    near_same(&json!(at600), &json!(100.0), 1e-6, "curve goes through the design point");
    let pnet = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 10 })),
            node("A", 10.0, 0.0, 10.0, 0.0, "junction", json!({})),
            node("J", 3000.0, 0.0, 60.0, 400.0, "junction", json!({})),
        ],
        vec![
            json!({ "id": "PU", "a": "R", "b": "A", "kind": "pump", "curve": curve }),
            pipe("P", "A", "J", Some(3000.0), 6.0, 130.0, json!({})),
        ],
    );
    let pr = solve(&pnet, "ft", &json!({}));
    near_same(&pr, &pj(WANT_PUMP), tol, "pump");
    near_same(&pr["pipes"]["PU"]["q"], &json!(400.0), 0.01, "pump delivers the demand");
    let pnet2 = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 0 })),
            node("A", 10.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("T", 4000.0, 0.0, 40.0, 0.0, "reservoir", json!({ "head": 40 })),
        ],
        vec![
            json!({ "id": "PU", "a": "R", "b": "A", "kind": "pump", "curve": curve }),
            pipe("P", "A", "T", Some(4000.0), 8.0, 130.0, json!({})),
        ],
    );
    near_same(&solve(&pnet2, "ft", &json!({})), &pj(WANT_PUMP2), tol, "pump free discharge");
    let off = solve(&pnet2, "ft", &json!({ "pumpOn": { "PU": false } }));
    near_same(&off, &pj(WANT_PUMP_OFF), tol, "pump switched off");
    near_same(&off["pipes"]["PU"]["q"], &json!(0.0), 1e-6, "an off pump pumps nothing");
    // ---- valves: PRV holds its setting, a check valve stops a back flow
    let vnet = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 300 })),
            node("A", 100.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("B", 600.0, 0.0, 0.0, 200.0, "junction", json!({})),
        ],
        vec![
            pipe("P1", "R", "A", Some(100.0), 10.0, 130.0, json!({})),
            json!({ "id": "V", "a": "A", "b": "B", "kind": "prv", "d": 8, "setting": 40 }),
        ],
    );
    let vr = solve(&vnet, "ft", &json!({}));
    near_same(&vr, &pj(WANT_PRV), tol, "prv");
    near_same(&vr["nodes"]["B"]["pressure"], &json!(40.0), 1e-6, "downstream pressure = the setting");
    assert_eq!(vr["pipes"]["V"]["status"], json!("active"));
    let weak = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 60 })),
            node("A", 100.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("B", 600.0, 0.0, 0.0, 200.0, "junction", json!({})),
        ],
        vec![
            pipe("P1", "R", "A", Some(100.0), 10.0, 130.0, json!({})),
            json!({ "id": "V", "a": "A", "b": "B", "kind": "prv", "d": 8, "setting": 40 }),
        ],
    );
    let wr = solve(&weak, "ft", &json!({}));
    near_same(&wr, &pj(WANT_WEAK), tol, "weak supply");
    assert_eq!(wr["pipes"]["V"]["status"], json!("open"), "supply below setting: valve open");
    let cv = net(
        vec![
            node("H", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 100 })),
            node("M", 500.0, 0.0, 0.0, 50.0, "junction", json!({})),
            node("L", 1000.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 150 })),
        ],
        vec![
            pipe("p1", "H", "M", Some(500.0), 8.0, 130.0, json!({})),
            pipe("p2", "M", "L", Some(500.0), 8.0, 130.0, json!({ "check": true })),
        ],
    );
    let cr = solve(&cv, "ft", &json!({}));
    near_same(&cr, &pj(WANT_CV), tol, "check valve");
    assert_eq!(cr["pipes"]["p2"]["status"], json!("closed"));
    let cv_open = net(
        vec![
            node("H", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 100 })),
            node("M", 500.0, 0.0, 0.0, 50.0, "junction", json!({})),
            node("L", 1000.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 150 })),
        ],
        vec![
            pipe("p1", "H", "M", Some(500.0), 8.0, 130.0, json!({})),
            pipe("p2", "M", "L", Some(500.0), 8.0, 130.0, json!({ "check": false })),
        ],
    );
    let or = solve(&cv_open, "ft", &json!({}));
    near_same(&or, &pj(WANT_CV_OPEN), tol, "no check valve: back flow");
    assert!(or["pipes"]["p2"]["q"].as_f64().unwrap_or(0.0) < 0.0, "negative flow");
    let closed = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 300 })),
            node("A", 100.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("B", 600.0, 0.0, 0.0, 200.0, "junction", json!({})),
        ],
        vec![
            pipe("P1", "R", "A", Some(100.0), 10.0, 130.0, json!({ "status": "closed" })),
            json!({ "id": "V", "a": "A", "b": "B", "kind": "prv", "d": 8, "setting": 40 }),
        ],
    );
    let cl = solve(&closed, "ft", &json!({}));
    near_same(&cl, &pj(WANT_CLOSED), tol, "closed pipe");
    assert!(
        cl["problems"].as_array().is_some_and(|p| p.iter().any(|x| x["code"] == json!("isolated"))),
        "a closed pipe leaves its far side isolated"
    );
    // ---- untrusted input
    let raw_bad = json!({ "nodes": [{ "id": "a", "x": "x", "y": 1 }, { "id": "a", "x": 0, "y": 0 }, { "id": "a", "x": 5, "y": 5 }, null, 7, { "x": 1, "y": 1 }, { "id": "n", "x": 1, "y": 1, "kind": "bad", "demand": -5 }],
        "pipes": [{ "id": "p", "a": "a", "b": "a" }, { "id": "q", "a": "a", "b": "zz" }, { "id": "ok", "a": "a", "b": "n", "d": -4, "length": "abc", "c": 9999 }], "settings": { "c": 9999, "step": 1 } });
    let cleaned = clean_water(Some(&raw_bad), "ft");
    same(&cleaned, &pj(WANT_CLEAN_BAD), "cleanWater bad");
    let br = solve(&raw_bad, "ft", &json!({}));
    near_same(&br, &pj(WANT_BAD_SOLVE), tol, "solve bad");
    assert!(br["problems"].as_array().is_some_and(|p| p.iter().any(|x| x["code"] == json!("nodiameter"))));
    let empty = json!([clean_water(None, "ft"), solve(&json!({}), "ft", &json!({}))]);
    near_same(&empty, &pj(WANT_EMPTY), tol, "empty and null");
    let tanks = clean_water(
        Some(&json!({ "nodes": [
            { "id": "T", "x": 0, "y": 0, "z": 10, "demand": 0, "kind": "tank", "level": 50, "minLevel": 2, "maxLevel": 12, "diameter": -1 },
            { "id": "T2", "x": 0, "y": 0, "z": 10, "demand": 0, "kind": "tank", "level": 1, "minLevel": 2, "maxLevel": null },
            { "id": "R", "x": 0, "y": 0, "z": 5, "demand": 0, "kind": "reservoir", "head": "25" }
        ], "pipes": [] })),
        "ft",
    );
    same(&tanks, &pj(WANT_TANKS), "cleanWater tanks");
    let huge_nodes: Vec<Value> = (0..6000).map(|i| node(&format!("n{i}"), i as f64, 0.0, 0.0, 0.0, "junction", json!({}))).collect();
    let huge = clean_water(Some(&json!({ "nodes": huge_nodes, "pipes": [] })), "ft");
    assert_eq!(huge["nodes"].as_array().map(|a| a.len()), Some(LIMITS_NODES), "node count limited");
    // ---- a 24 × 25 grid (600 nodes: the conjugate gradient path)
    let nx = 24usize;
    let ny = 25usize;
    let mut gnodes: Vec<Value> = vec![node("R", -100.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 250 }))];
    let mut gpipes: Vec<Value> = vec![pipe("feed", "R", "g0_0", Some(100.0), 24.0, 130.0, json!({}))];
    for i in 0..nx {
        for j in 0..ny {
            gnodes.push(node(&format!("g{i}_{j}"), (i as f64) * 300.0, (j as f64) * 300.0, 10.0, 5.0, "junction", json!({})));
        }
    }
    for i in 0..nx {
        for j in 0..ny {
            if i + 1 < nx {
                gpipes.push(pipe(
                    &format!("h{i}_{j}"),
                    &format!("g{i}_{j}"),
                    &format!("g{}_{j}", i + 1),
                    Some(300.0),
                    10.0,
                    130.0,
                    json!({}),
                ));
            }
            if j + 1 < ny {
                gpipes.push(pipe(
                    &format!("v{i}_{j}"),
                    &format!("g{i}_{j}"),
                    &format!("g{i}_{}", j + 1),
                    Some(300.0),
                    10.0,
                    130.0,
                    json!({}),
                ));
            }
        }
    }
    let gnet = net(gnodes.clone(), gpipes.clone());
    let gr = solve(&gnet, "ft", &json!({}));
    let want_grid = pj(WANT_GRID);
    near_same(
        &json!({ "ok": gr["ok"], "converged": gr["converged"], "iterations": gr["iterations"], "feed_q": gr["pipes"]["feed"]["q"], "feed_hl": gr["pipes"]["feed"]["hl"], "g0_0": gr["nodes"]["g0_0"], "g23_24": gr["nodes"]["g23_24"], "demand": gr["totals"]["demand"], "supplied": gr["totals"]["supplied"], "npipes": gr["pipes"].as_object().map(|m| m.len()), "nnodes": gr["nodes"].as_object().map(|m| m.len()) }),
        &want_grid,
        1e-6,
        "600-node grid",
    );
    near_same(&gr["pipes"]["feed"]["q"], &json!(3000.0), 1e-4, "feed carries every demand");
    let mut worst = 0.0f64;
    for nn in gnodes.iter().skip(1) {
        let id = nn["id"].as_str().unwrap_or("");
        let mut sum = -5.0f64;
        for p in gpipes.iter() {
            let qv = gr["pipes"][p["id"].as_str().unwrap_or("")]["q"].as_f64().unwrap_or(0.0);
            if p["b"] == json!(id) {
                sum += qv;
            }
            if p["a"] == json!(id) {
                sum -= qv;
            }
        }
        worst = worst.max(sum.abs());
    }
    assert!(worst < 1e-3, "continuity at 600 nodes: worst {worst}");
    assert!(
        gr["nodes"]["g0_0"]["head"].as_f64().unwrap_or(0.0) > gr["nodes"]["g23_24"]["head"].as_f64().unwrap_or(0.0),
        "the far corner head is lower"
    );
}
const WANT_FIRE: &str = r#"{"atFlow":{"flow":1000,"minPressure":95.21689330361309,"at":"3","nodePressure":95.21689330361309,"problems":[]},"available":5244.145271567504,"residual":20,"base":99.60645155301258,"d":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}}"#;
const WANT_FIRE_NOFLOW: &str = r#"{"atFlow":null,"available":5244.145271567504,"residual":20,"base":99.60645155301258,"d":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}}"#;
const WANT_FIRE_BAD: &str = r#"{"error":"node"}"#;
const WANT_FIRE_MISSING: &str = r#"{"error":"node"}"#;
const WANT_FIRE_M: &str = r#"{"atFlow":{"flow":20,"minPressure":545.6409092218945,"at":"2","nodePressure":545.6409092218945,"problems":[]},"available":54.85390979101794,"residual":140,"base":661.9671299393112,"d":{"minP":140,"maxP":700,"vMax":3,"c":130,"step":3600,"duration":24,"pattern":[]}}"#;
const WANT_EXT_TANK: &str = r#"{"steps":[{"t":0,"mult":1,"nodes":{"T":{"head":113.99999999999999,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-100.00000000000108},"J":{"head":113.74309389950871,"pressure":14.628542268972309,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":100.00000000000108,"v":0.6382776727789933,"hl":0.25690610049129087,"hl1000":0.25690610049129087,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":14,"inflow":-100.00000000000108}},"ok":true,"problems":[{"code":"lowp","id":"J","value":14.628542268972309,"limit":20}]},{"t":3600,"mult":1,"nodes":{"T":{"head":111.44688930888402,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-99.99999999999619},"J":{"head":111.18998320839276,"pressure":13.521699850384886,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":99.99999999999619,"v":0.6382776727789621,"hl":0.25690610049126755,"hl1000":0.25690610049126755,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":11.446889308884028,"inflow":-99.99999999999619}},"ok":true,"problems":[{"code":"lowp","id":"J","value":13.521699850384886,"limit":20}]},{"t":7200,"mult":2,"nodes":{"T":{"head":108.89377861776816,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-200.0000000000009},"J":{"head":107.96634684743647,"pressure":12.124166449728593,"demand":200,"kind":"junction","z":80}},"pipes":{"P":{"q":200.0000000000009,"v":1.2765553455579786,"hl":0.9274317703316937,"hl1000":0.9274317703316937,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":8.89377861776818,"inflow":-200.0000000000009}},"ok":true,"problems":[{"code":"lowp","id":"J","value":12.124166449728593,"limit":20}]},{"t":10800,"mult":0,"nodes":{"T":{"head":103.78755723553627,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-1.1457606966632819e-07},"J":{"head":103.78755723553623,"pressure":10.312548325650315,"demand":0,"kind":"junction","z":80}},"pipes":{"P":{"q":1.1457606966632819e-07,"v":7.313134710278697e-10,"hl":3.496765431890257e-14,"hl1000":3.496765431890257e-14,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":3.7875572355362683,"inflow":-1.1457606966632819e-07}},"ok":false,"problems":[{"code":"noconverge","iterations":301},{"code":"lowp","id":"J","value":10.312548325650315,"limit":20}]},{"t":14400,"mult":1,"nodes":{"T":{"head":103.78755723261101,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-99.99999999999864},"J":{"head":103.53065113211973,"pressure":10.201172593354471,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":99.99999999999864,"v":0.6382776727789777,"hl":0.2569061004912792,"hl1000":0.2569061004912792,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":3.7875572326110145,"inflow":-99.99999999999864}},"ok":true,"problems":[{"code":"lowp","id":"J","value":10.201172593354471,"limit":20}]}],"problems":[],"dt":3600}"#;
const WANT_EXT_DRY: &str = r#"{"steps":[{"t":0,"mult":1,"nodes":{"T":{"head":101,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-100.00000000000354},"J":{"head":100.7430938995087,"pressure":8.992691268972306,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":100.00000000000354,"v":0.6382776727790089,"hl":0.2569061004913025,"hl1000":0.2569061004913025,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":1,"inflow":-100.00000000000354}},"ok":true,"problems":[{"code":"lowp","id":"J","value":8.992691268972306,"limit":20}]},{"t":3600,"mult":1,"nodes":{"T":{"head":100,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-100.000000000006},"J":{"head":99.74309389950868,"pressure":8.559164268972301,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":100.000000000006,"v":0.6382776727790246,"hl":0.2569061004913142,"hl1000":0.2569061004913142,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":0,"inflow":-100.000000000006}},"ok":true,"problems":[{"code":"lowp","id":"J","value":8.559164268972301,"limit":20}]},{"t":7200,"mult":2,"nodes":{"T":{"head":100,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-200.0000000000009},"J":{"head":99.0725682296683,"pressure":8.268473286903411,"demand":200,"kind":"junction","z":80}},"pipes":{"P":{"q":200.0000000000009,"v":1.2765553455579786,"hl":0.9274317703316937,"hl1000":0.9274317703316937,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":0,"inflow":-200.0000000000009}},"ok":true,"problems":[{"code":"lowp","id":"J","value":8.268473286903411,"limit":20}]},{"t":10800,"mult":0,"nodes":{"T":{"head":100,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-1.756998044559244e-08},"J":{"head":100,"pressure":8.670539999999999,"demand":0,"kind":"junction","z":80}},"pipes":{"P":{"q":1.756998044559244e-08,"v":1.121452622958504e-10,"hl":0,"hl1000":0,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":0,"inflow":-1.756998044559244e-08}},"ok":false,"problems":[{"code":"noconverge","iterations":301},{"code":"lowp","id":"J","value":8.670539999999999,"limit":20}]},{"t":14400,"mult":1,"nodes":{"T":{"head":100,"pressure":null,"demand":0,"kind":"tank","z":100,"inflow":-100.000000000006},"J":{"head":99.74309389950868,"pressure":8.559164268972301,"demand":100,"kind":"junction","z":80}},"pipes":{"P":{"q":100.000000000006,"v":0.6382776727790246,"hl":0.2569061004913142,"hl1000":0.2569061004913142,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":0,"inflow":-100.000000000006}},"ok":true,"problems":[{"code":"lowp","id":"J","value":8.559164268972301,"limit":20}]}],"problems":[{"code":"tankempty","id":"T","t":3600},{"code":"tankempty","id":"T","t":7200},{"code":"tankempty","id":"T","t":10800},{"code":"tankempty","id":"T","t":14400}],"dt":3600}"#;
const WANT_EXT_PUMPED: &str = r#"{"steps":[{"t":0,"mult":1,"nodes":{"R":{"head":0,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-957.3051651614072},"A":{"head":6.685309861153992,"pressure":2.8982623281765063,"demand":0,"kind":"junction","z":0},"T":{"head":5,"pressure":null,"demand":0,"kind":"tank","z":0,"inflow":957.3051651614071}},"pipes":{"PU":{"q":957.3051651614072,"v":null,"hl":-6.685309861153992,"hl1000":null,"status":"open","kind":"pump"},"P":{"q":957.3051651614071,"v":6.110265129585261,"hl":1.6853098611539923,"hl1000":16.85309861153992,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":5,"inflow":957.3051651614071}},"ok":true,"problems":[{"code":"lowp","id":"A","value":2.8982623281765063,"limit":20}]},{"t":3600,"mult":1,"nodes":{"R":{"head":0,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":0},"A":{"head":29.441060518311314,"pressure":12.763494643321948,"demand":0,"kind":"junction","z":0},"T":{"head":29.44106051834104,"pressure":null,"demand":0,"kind":"tank","z":0,"inflow":-0.0014222099703877654}},"pipes":{"PU":{"q":0,"v":null,"hl":-29.441060518311314,"hl1000":null,"status":"closed","kind":"pump"},"P":{"q":-0.0014222099703877654,"v":9.077648701021739e-06,"hl":-2.972833411345367e-11,"hl1000":2.9728334113453665e-10,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":29.44106051834104,"inflow":-0.0014222099703877654}},"ok":true,"problems":[{"code":"lowp","id":"A","value":12.763494643321948,"limit":20}]},{"t":7200,"mult":1,"nodes":{"R":{"head":0,"pressure":null,"demand":0,"kind":"reservoir","z":0,"inflow":-785.7309651528391},"A":{"head":30.61004334848194,"pressure":13.27028026273733,"demand":0,"kind":"junction","z":0},"T":{"head":29.441024207746235,"pressure":null,"demand":0,"kind":"tank","z":0,"inflow":785.7309651528379}},"pipes":{"PU":{"q":785.7309651528391,"v":null,"hl":-30.61004334848194,"hl1000":null,"status":"open","kind":"pump"},"P":{"q":785.7309651528379,"v":5.015145318681402,"hl":1.1690191407357051,"hl1000":11.69019140735705,"status":"open","kind":"pipe"}},"tanks":{"T":{"level":29.441024207746235,"inflow":785.7309651528379}},"ok":true,"problems":[{"code":"lowp","id":"A","value":13.27028026273733,"limit":20}]}],"problems":[],"dt":3600}"#;
const WANT_INP_BACK: &str = r#"{"water":{"nodes":[{"id":"A","name":"","x":100,"y":0,"z":10,"demand":20,"kind":"junction"},{"id":"B","name":"","x":100,"y":100,"z":5,"demand":30,"kind":"junction"},{"id":"R","name":"","x":0,"y":0,"z":100,"demand":0,"kind":"reservoir","head":100},{"id":"T","name":"","x":200,"y":0,"z":10,"demand":0,"kind":"tank","level":5,"minLevel":1,"maxLevel":12,"diameter":30}],"pipes":[{"id":"p1","name":"","a":"R","b":"A","kind":"pipe","status":"open","length":150,"d":12,"c":130,"minor":1.5,"check":false},{"id":"p2","name":"","a":"A","b":"B","kind":"pipe","status":"open","length":200,"d":8,"c":120,"minor":0,"check":true},{"id":"p3","name":"","a":"A","b":"T","kind":"pipe","status":"open","length":220,"d":8,"c":125,"minor":0,"check":false},{"id":"pu","name":"","a":"B","b":"T","kind":"pump","status":"open","length":null,"d":null,"c":null,"minor":0,"curve":[[100,50]],"pattern":[]},{"id":"v","name":"","a":"B","b":"A","kind":"prv","status":"open","length":null,"d":6,"c":null,"minor":0,"setting":40}],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":12,"pattern":[0.5,1,1.5]}},"notes":[],"units":"ft"}"#;
const WANT_INP_SOLVE: &str = r#"{"ok":true,"converged":true,"iterations":9,"nodes":{"R":{"head":100,"pressure":null,"demand":0,"kind":"reservoir","z":100,"inflow":-4943.023407605919},"A":{"head":88.0815311803881,"pressure":33.850451968040105,"demand":20,"kind":"junction","z":10},"T":{"head":15,"pressure":null,"demand":0,"kind":"tank","z":10,"inflow":4893.023407605934},"B":{"head":87.89784524313045,"pressure":35.938454154718606,"demand":30,"kind":"junction","z":5}},"pipes":{"p1":{"q":4943.023407605919,"v":14.022317675994495,"hl":11.918468819611899,"hl1000":79.45645879741267,"status":"open","kind":"pipe"},"p2":{"q":183.64563153922128,"v":1.1721690631488138,"hl":0.18368593725765417,"hl1000":0.9184296862882708,"status":"open","kind":"pipe"},"p3":{"q":4603.646217980234,"v":29.38404594310206,"hl":73.0815311803881,"hl1000":332.1887780926732,"status":"open","kind":"pipe"},"pu":{"q":289.37718962570057,"v":null,"hl":72.89784524313045,"hl1000":null,"status":"open","kind":"pump"},"v":{"q":-135.7315580864791,"v":1.5401675203218435,"hl":-0.18368593725765417,"hl1000":null,"status":"open","kind":"prv"}},"problems":[{"code":"fast","id":"p1","value":14.022317675994495,"limit":10},{"code":"fast","id":"p3","value":29.38404594310206,"limit":10},{"code":"pumpfar","id":"pu"}],"totals":{"demand":50,"supplied":4943.023407605919},"units":"ft"}"#;
const WANT_INP_BACK_SOLVE: &str = r#"{"ok":true,"converged":true,"iterations":9,"nodes":{"A":{"head":88.0815311803881,"pressure":33.850451968040105,"demand":20,"kind":"junction","z":10},"B":{"head":87.89784524313045,"pressure":35.938454154718606,"demand":30,"kind":"junction","z":5},"R":{"head":100,"pressure":null,"demand":0,"kind":"reservoir","z":100,"inflow":-4943.023407605919},"T":{"head":15,"pressure":null,"demand":0,"kind":"tank","z":10,"inflow":4893.023407605934}},"pipes":{"p1":{"q":4943.023407605919,"v":14.022317675994495,"hl":11.918468819611899,"hl1000":79.45645879741267,"status":"open","kind":"pipe"},"p2":{"q":183.64563153922128,"v":1.1721690631488138,"hl":0.18368593725765417,"hl1000":0.9184296862882708,"status":"open","kind":"pipe"},"p3":{"q":4603.646217980234,"v":29.38404594310206,"hl":73.0815311803881,"hl1000":332.1887780926732,"status":"open","kind":"pipe"},"pu":{"q":289.37718962570057,"v":null,"hl":72.89784524313045,"hl1000":null,"status":"open","kind":"pump"},"v":{"q":-135.7315580864791,"v":1.5401675203218435,"hl":-0.18368593725765417,"hl1000":null,"status":"open","kind":"prv"}},"problems":[{"code":"fast","id":"p1","value":14.022317675994495,"limit":10},{"code":"fast","id":"p3","value":29.38404594310206,"limit":10},{"code":"pumpfar","id":"pu"}],"totals":{"demand":50,"supplied":4943.023407605919},"units":"ft"}"#;
const WANT_INP_SI_BACK: &str = r#"{"water":{"nodes":[{"id":"J","name":"","x":100,"y":0,"z":0,"demand":5,"kind":"junction"},{"id":"R","name":"","x":0,"y":0,"z":30,"demand":0,"kind":"reservoir","head":30}],"pipes":[{"id":"P","name":"","a":"R","b":"J","kind":"pipe","status":"open","length":100,"d":200,"c":130,"minor":0,"check":false}],"settings":{"minP":140,"maxP":700,"vMax":3,"c":130,"step":3600,"duration":24,"pattern":[]}},"notes":[],"units":"m"}"#;
const WANT_INP_BAD: &str = r#"[{"water":null,"notes":["units:CMH"]},{"water":{"nodes":[],"pipes":[],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}},"notes":["headloss:D-W"],"units":"ft"}]"#;
const WANT_INP_PAT: &str = r#"{"water":{"nodes":[{"id":"J","name":"","x":100,"y":0,"z":0,"demand":10,"kind":"junction"},{"id":"R","name":"","x":0,"y":0,"z":100,"demand":0,"kind":"reservoir","head":100}],"pipes":[{"id":"P","name":"","a":"R","b":"J","kind":"pipe","status":"open","length":100,"d":8,"c":130,"minor":0,"check":false}],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":6,"pattern":[0.5,0.5,1,1,1.5,1.5]}},"notes":[],"units":"ft"}"#;
const WANT_INP_NOTES: &str = r#"{"water":{"nodes":[{"id":"R","name":"","x":0,"y":0,"z":0,"demand":0,"kind":"junction"},{"id":"J","name":"","x":0,"y":0,"z":100,"demand":0,"kind":"junction"}],"pipes":[{"id":"P","name":"","a":"R","b":"J","kind":"pipe","status":"open","length":100,"d":8,"c":130,"minor":0,"check":false}],"settings":{"minP":20,"maxP":100,"vMax":10,"c":130,"step":3600,"duration":24,"pattern":[]}},"notes":["pump-power:PU","valve:FCV"],"units":"ft"}"#;
const WANT_INP_BIG: &str = r#"{"water":null,"notes":["too-big"]}"#;
const WANT_INP_ODD: &str = r#""[TITLE]\nCadCraft water mains\n\n[JUNCTIONS]\n;ID  Elevation  Demand\nJ\t0\t1\n\n[RESERVOIRS]\n;ID  Head\nR\t10\n\n[TANKS]\n;ID  Elevation  InitLevel  MinLevel  MaxLevel  Diameter  MinVol\n\n[PIPES]\n;ID  Node1  Node2  Length  Diameter  Roughness  MinorLoss  Status\nP\tR\tJ\t50\t8\t130\t0\tClosed\n\n[PUMPS]\n;ID  Node1  Node2  Parameters\n\n[VALVES]\n;ID  Node1  Node2  Diameter  Type  Setting  MinorLoss\n\n[CURVES]\n;ID  Flow  Head\n\n[PATTERNS]\n1\t1\t2\t3\t4\t5\t6\n1\t7\n\n[TIMES]\nDuration\t24:00\nHydraulic Timestep\t0:01\n\n[OPTIONS]\nUnits\tGPM\nHeadloss\tH-W\nPattern\t1\n\n[COORDINATES]\n;Node  X  Y\nR\t0\t0\nJ\t50\t0\n\n[END]\n""#;
const WANT_INP_FT: &str = r#""[TITLE]\nCadCraft water mains\n\n[JUNCTIONS]\n;ID  Elevation  Demand\nA\t10\t20\nB\t5\t30\n\n[RESERVOIRS]\n;ID  Head\nR\t100\n\n[TANKS]\n;ID  Elevation  InitLevel  MinLevel  MaxLevel  Diameter  MinVol\nT\t10\t5\t1\t12\t30\t0\n\n[PIPES]\n;ID  Node1  Node2  Length  Diameter  Roughness  MinorLoss  Status\np1\tR\tA\t150\t12\t130\t1.5\tOpen\np2\tA\tB\t200\t8\t120\t0\tCV\np3\tA\tT\t220\t8\t125\t0\tOpen\n\n[PUMPS]\n;ID  Node1  Node2  Parameters\npu\tB\tT\tHEAD C_pu\n\n[VALVES]\n;ID  Node1  Node2  Diameter  Type  Setting  MinorLoss\nv\tB\tA\t6\tPRV\t40\t0\n\n[CURVES]\n;ID  Flow  Head\nC_pu\t100\t50\n\n[PATTERNS]\n1\t0.5\t1\t1.5\n\n[TIMES]\nDuration\t12:00\nHydraulic Timestep\t1:00\n\n[OPTIONS]\nUnits\tGPM\nHeadloss\tH-W\nPattern\t1\n\n[COORDINATES]\n;Node  X  Y\nR\t0\t0\nA\t100\t0\nT\t200\t0\nB\t100\t100\n\n[END]\n""#;
const WANT_INP_SI: &str = r#""[TITLE]\nCadCraft water mains\n\n[JUNCTIONS]\n;ID  Elevation  Demand\nJ\t0\t5\n\n[RESERVOIRS]\n;ID  Head\nR\t30\n\n[TANKS]\n;ID  Elevation  InitLevel  MinLevel  MaxLevel  Diameter  MinVol\n\n[PIPES]\n;ID  Node1  Node2  Length  Diameter  Roughness  MinorLoss  Status\nP\tR\tJ\t100\t200\t130\t0\tOpen\n\n[PUMPS]\n;ID  Node1  Node2  Parameters\n\n[VALVES]\n;ID  Node1  Node2  Diameter  Type  Setting  MinorLoss\n\n[CURVES]\n;ID  Flow  Head\n\n[TIMES]\nDuration\t24:00\nHydraulic Timestep\t1:00\n\n[OPTIONS]\nUnits\tLPS\nHeadloss\tH-W\nPattern\t1\n\n[COORDINATES]\n;Node  X  Y\nR\t0\t0\nJ\t100\t0\n\n[END]\n""#;

#[test]
fn the_water_fire_flow_extended_period_and_epanet_text() {
    let tol = 1e-6;
    // ---- fire flow at node 3: the flow that leaves 20 psi at the weakest node, and the 1000 gpm draw
    let ffnet = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 230 })),
            node("1", 500.0, 0.0, 0.0, 50.0, "junction", json!({})),
            node("2", 1000.0, 0.0, 0.0, 50.0, "junction", json!({})),
            node("3", 1000.0, 500.0, 0.0, 50.0, "junction", json!({})),
            node("4", 500.0, 500.0, 0.0, 50.0, "junction", json!({})),
        ],
        vec![
            pipe("a", "R", "1", Some(500.0), 10.0, 130.0, json!({})),
            pipe("b", "1", "2", Some(500.0), 8.0, 130.0, json!({})),
            pipe("c", "2", "3", Some(500.0), 8.0, 130.0, json!({})),
            pipe("d", "3", "4", Some(500.0), 8.0, 130.0, json!({})),
            pipe("e", "4", "1", Some(500.0), 8.0, 130.0, json!({})),
        ],
    );
    let ff = fire_flow(&ffnet, "ft", "3", &json!({ "flow": 1000, "residual": 20 }));
    near_same(&ff, &pj(WANT_FIRE), tol, "fireFlow");
    let avail = ff["available"].as_f64().unwrap_or(f64::NAN);
    assert!(avail > 0.0 && ff["base"].as_f64().unwrap_or(0.0) > 20.0, "available at 20 psi");
    let drawn = solve(&ffnet, "ft", &json!({ "extra": { "3": avail } }));
    let mut m = f64::INFINITY;
    for n in drawn["nodes"].as_object().map(|o| o.values()).into_iter().flatten() {
        if let Some(p) = n.get("pressure").and_then(Value::as_f64) {
            m = m.min(p);
        }
    }
    near_same(&json!(m), &json!(20.0), 0.05, "the reported flow leaves exactly the residual");
    assert!(
        ff["atFlow"]["minPressure"].as_f64().unwrap_or(f64::INFINITY) < ff["base"].as_f64().unwrap_or(0.0),
        "a draw lowers the pressure"
    );
    same(&fire_flow(&ffnet, "ft", "3", &json!({ "residual": 20 })), &pj(WANT_FIRE_NOFLOW), "fireFlow without a draw");
    same(&fire_flow(&ffnet, "ft", "R", &json!({})), &pj(WANT_FIRE_BAD), "fire flow at a reservoir");
    same(&fire_flow(&ffnet, "ft", "zz", &json!({})), &pj(WANT_FIRE_MISSING), "fire flow at an unknown node");
    let netm = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 70 })),
            node("1", 500.0, 0.0, 0.0, 10.0, "junction", json!({})),
            node("2", 1000.0, 0.0, 0.0, 10.0, "junction", json!({})),
        ],
        vec![pipe("a", "R", "1", Some(500.0), 200.0, 130.0, json!({})), pipe("b", "1", "2", Some(500.0), 150.0, 130.0, json!({}))],
    );
    near_same(&fire_flow(&netm, "m", "2", &json!({ "flow": 20, "residual": 140 })), &pj(WANT_FIRE_M), tol, "fireFlow metric");
    // ---- extended period: tank levels and the pattern
    let tanknet = net(
        vec![
            node("T", 0.0, 0.0, 100.0, 0.0, "tank", json!({ "level": 14, "minLevel": 0, "maxLevel": 20, "diameter": 20 })),
            node("J", 1000.0, 0.0, 80.0, 100.0, "junction", json!({})),
        ],
        vec![pipe("P", "T", "J", Some(1000.0), 8.0, 130.0, json!({}))],
    );
    let mut tn = tanknet.clone();
    tn["settings"] = json!({ "pattern": [1, 1, 2, 0], "step": 3600, "duration": 4 });
    let e = extended(&tn, "ft", &json!({}));
    near_same(&e, &pj(WANT_EXT_TANK), tol, "extended tank");
    let esteps = e["steps"].as_array().cloned().unwrap_or_default();
    assert_eq!(esteps.len(), 5, "5 states for 4 hours");
    let area = std::f64::consts::PI * 20.0 * 20.0 / 4.0;
    let volft3 = |gpm: f64, s: f64| gpm * 0.133681 * s / 60.0;
    let lv1 = 14.0 - volft3(100.0, 3600.0) / area;
    near_same(&esteps[1]["tanks"]["T"]["level"], &json!(lv1), 1e-3, "level after one hour at 100 gpm by hand");
    let lv3 = lv1 - volft3(100.0, 3600.0) / area - volft3(200.0, 3600.0) / area;
    near_same(&esteps[3]["tanks"]["T"]["level"], &json!(lv3), 1e-3, "after the 2x hour as well");
    near_same(&esteps[3]["mult"], &json!(0.0), 1e-9, "step 3 has the 0 pattern value");
    let mut dryn = tn.clone();
    dryn["nodes"][0]["level"] = json!(1);
    let dry = extended(&dryn, "ft", &json!({}));
    near_same(&dry, &pj(WANT_EXT_DRY), tol, "extended dry tank");
    assert!(
        dry["problems"].as_array().is_some_and(|p| p.iter().any(|x| x["code"] == json!("tankempty"))),
        "a tank that runs empty is named"
    );
    let mut pumped_net = net(
        vec![
            node("R", 0.0, 0.0, 0.0, 0.0, "reservoir", json!({ "head": 0 })),
            node("A", 5.0, 0.0, 0.0, 0.0, "junction", json!({})),
            node("T", 100.0, 0.0, 0.0, 0.0, "tank", json!({ "level": 5, "minLevel": 0, "maxLevel": 30, "diameter": 20 })),
        ],
        vec![
            json!({ "id": "PU", "a": "R", "b": "A", "kind": "pump", "curve": [[500, 60]], "pattern": [1, 0] }),
            pipe("P", "A", "T", Some(100.0), 8.0, 130.0, json!({})),
        ],
    );
    pumped_net["settings"] = json!({ "duration": 2, "step": 3600 });
    let pumped = extended(&pumped_net, "ft", &json!({}));
    near_same(&pumped, &pj(WANT_EXT_PUMPED), tol, "extended pumped tank");
    let psteps = pumped["steps"].as_array().cloned().unwrap_or_default();
    assert!(psteps[1]["tanks"]["T"]["level"].as_f64().unwrap_or(0.0) > 5.0, "a pump on for one hour fills the tank");
    // ---- the EPANET text out and back
    let epnet = net(
        vec![
            node("R", 0.0, 0.0, 100.0, 0.0, "reservoir", json!({ "head": 100 })),
            node("A", 100.0, 0.0, 10.0, 20.0, "junction", json!({})),
            node("T", 200.0, 0.0, 10.0, 0.0, "tank", json!({ "level": 5, "minLevel": 1, "maxLevel": 12, "diameter": 30 })),
            node("B", 100.0, 100.0, 5.0, 30.0, "junction", json!({})),
        ],
        vec![
            pipe("p1", "R", "A", Some(150.0), 12.0, 130.0, json!({ "minor": 1.5 })),
            pipe("p2", "A", "B", Some(200.0), 8.0, 120.0, json!({ "check": true })),
            pipe("p3", "A", "T", Some(220.0), 8.0, 125.0, json!({})),
            json!({ "id": "pu", "a": "B", "b": "T", "kind": "pump", "curve": [[100, 50]] }),
            json!({ "id": "v", "a": "B", "b": "A", "kind": "prv", "d": 6, "setting": 40 }),
        ],
    );
    let mut epin = epnet.clone();
    epin["settings"] = json!({ "pattern": [0.5, 1, 1.5], "duration": 12, "step": 3600 });
    let txt = write_inp(&epin, "ft");
    let want_ft = pj(WANT_INP_FT);
    assert_eq!(txt, want_ft.as_str().unwrap_or(""), "writeInp ft");
    assert!(
        txt.contains("[JUNCTIONS]")
            && txt.contains("[RESERVOIRS]")
            && txt.contains("[END]")
            && txt.contains("Units	GPM")
            && txt.contains("Headloss	H-W"),
        "the text has the EPANET sections"
    );
    let back = read_inp(&txt);
    near_same(&back, &pj(WANT_INP_BACK), tol, "readInp ft");
    assert_eq!(back["water"]["nodes"].as_array().map(|a| a.len()), Some(4));
    assert_eq!(back["water"]["pipes"].as_array().map(|a| a.len()), Some(5));
    near_same(&solve(&epin, "ft", &json!({})), &pj(WANT_INP_SOLVE), tol, "solve original");
    near_same(&solve(&back["water"], "ft", &json!({})), &pj(WANT_INP_BACK_SOLVE), 1e-3, "the round trip solves to the same network");
    near_same(&back["water"]["settings"]["pattern"], &json!([0.5, 1, 1.5]), 1e-12, "pattern kept");
    near_same(&back["water"]["settings"]["duration"], &json!(12.0), 1e-12, "duration kept");
    let si_txt = write_inp(
        &net(
            vec![
                node("R", 0.0, 0.0, 30.0, 0.0, "reservoir", json!({ "head": 30 })),
                node("J", 100.0, 0.0, 0.0, 5.0, "junction", json!({})),
            ],
            vec![pipe("P", "R", "J", Some(100.0), 200.0, 130.0, json!({}))],
        ),
        "m",
    );
    assert_eq!(si_txt, pj(WANT_INP_SI).as_str().unwrap_or(""), "writeInp metric");
    let si_back = read_inp(&si_txt);
    near_same(&si_back, &pj(WANT_INP_SI_BACK), tol, "readInp metric");
    assert_eq!(si_back["units"], json!("m"));
    let bad = json!([
        read_inp(
            "[OPTIONS]
Units CMH
"
        ),
        read_inp(
            "[PIPES]
x a b 1 1 1 0 Open
[OPTIONS]
Headloss D-W
"
        )
    ]);
    near_same(&bad, &pj(WANT_INP_BAD), tol, "unknown units refused, Darcy-Weisbach noted");
    assert_eq!(bad[0]["water"], Value::Null);
    assert_eq!(bad[0]["notes"][0], json!("units:CMH"));
    let pat_read = read_inp(
        "[OPTIONS]
Units GPM
[TIMES]
Hydraulic Timestep 1:00
Pattern Timestep 2:00
Duration 6:00
[PATTERNS]
1 0.5 1 1.5
[JUNCTIONS]
J 0 10
[RESERVOIRS]
R 100
[PIPES]
P R J 100 8 130 0 Open
[COORDINATES]
R 0 0
J 100 0
",
    );
    near_same(&pat_read, &pj(WANT_INP_PAT), tol, "pattern timestep repeated to the hydraulic step");
    near_same(&pat_read["water"]["settings"]["pattern"], &json!([0.5, 0.5, 1.0, 1.0, 1.5, 1.5]), 1e-12, "pattern expanded");
    let notes_read = read_inp(
        "[OPTIONS]
Units GPM
[PUMPS]
PU R J POWER 5
[VALVES]
V A B 8 FCV 40 0
[JUNCTIONS]
R 0 0
J 100 0
[PIPES]
P R J 100 8 130 0 Open
",
    );
    near_same(&notes_read, &pj(WANT_INP_NOTES), tol, "pump power and non-PRV valve noted");
    assert_eq!(notes_read["notes"], json!(["pump-power:PU", "valve:FCV"]));
    let big = "x".repeat(8 * 1024 * 1024 + 1);
    same(&read_inp(&big), &pj(WANT_INP_BIG), "too-big refused");
    let mut oddnet = net(
        vec![node("R", 0.0, 0.0, 10.0, 0.0, "reservoir", json!({ "head": 10 })), node("J", 50.0, 0.0, 0.0, 1.0, "junction", json!({}))],
        vec![pipe("P", "R", "J", None, 8.0, 130.0, json!({ "status": "closed" }))],
    );
    oddnet["settings"] = json!({ "pattern": [1, 2, 3, 4, 5, 6, 7], "duration": 24, "step": 60 });
    let odd = write_inp(&oddnet, "ft");
    assert_eq!(odd, pj(WANT_INP_ODD).as_str().unwrap_or(""), "writeInp odd: pattern wraps at 6, the 1-minute step and the computed length");
}
