//! `arcs/arcs.js` (cc-arcs) against the JS module run under node: the methods and roles tables, circle3, arcThrough,
//! every solve method (and its error codes), pointerValue for each role kind, drag, and the point helpers.

use cc_markup::arcs_lib::*;
use cc_markup::json::stringify;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}
fn p(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y })
}

#[test]
fn the_arc_geometry() {
    assert_eq!(
        stringify(&methods()),
        stringify(&want(
            r##"{"3P":{"name":"3-Point","steps":["point","point","point"]},"SCE":{"name":"Start, Center, End","steps":["point","point","point"]},"SCA":{"name":"Start, Center, Angle","steps":["point","point","angle"]},"SCL":{"name":"Start, Center, Length","steps":["point","point","length"]},"SEA":{"name":"Start, End, Angle","steps":["point","point","angle"]},"SED":{"name":"Start, End, Direction","steps":["point","point","direction"]},"SER":{"name":"Start, End, Radius","steps":["point","point","radius"]},"CSE":{"name":"Center, Start, End","steps":["point","point","point"]},"CSA":{"name":"Center, Start, Angle","steps":["point","point","angle"]},"CSL":{"name":"Center, Start, Length","steps":["point","point","length"]},"CON":{"name":"Continue","steps":["point"]}}"##
        ))
    );
    assert_eq!(method_ids(), ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL", "CON"]);
    assert_eq!(
        stringify(&roles_json()),
        stringify(&want(
            r##"{"3P":["start","second","end"],"SCE":["start","center","end"],"SCA":["start","center","angle"],"SCL":["start","center","length"],"SEA":["start","end","angle"],"SED":["start","end","direction"],"SER":["start","end","radius"],"CSE":["center","start","end"],"CSA":["center","start","angle"],"CSL":["center","start","length"],"CON":["end"]}"##
        ))
    );
    assert_eq!(stringify(&circle3(&p(80.0, 50.0), &p(50.0, 80.0), &p(20.0, 50.0))), stringify(&want(r##"{"cx":50,"cy":50,"r":30}"##)));
    assert!(circle3(&p(0.0, 0.0), &p(1.0, 0.0), &p(2.0, 0.0)).is_null());
    assert_eq!(
        stringify(&arc_through(&p(80.0, 50.0), &p(50.0, 80.0), &p(20.0, 50.0))),
        stringify(&want(r##"{"cx":50,"cy":50,"r":30,"a0":0,"a1":3.141592653589793}"##))
    );
    assert_eq!(
        stringify(&arc_through(&p(20.0, 50.0), &p(50.0, 20.0), &p(80.0, 50.0))),
        stringify(&want(r##"{"cx":50,"cy":50,"r":30,"a0":3.141592653589793,"a1":0}"##))
    );
    assert!(arc_through(&p(0.0, 0.0), &p(1.0, 0.0), &p(2.0, 0.0)).is_null());
    assert_eq!(
        stringify(&solve("3P", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},{"x":20,"y":50}]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":3.141592653589793}}"##))
    );
    assert_eq!(
        stringify(&solve("SCE", &want(r##"[{"x":80,"y":50},{"x":50,"y":50},{"x":50,"y":80}]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert_eq!(
        stringify(&solve("SCA", &want(r##"[{"x":80,"y":50},{"x":50,"y":50},1.5707963267948966]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert_eq!(
        stringify(&solve("SCL", &want(r##"[{"x":80,"y":50},{"x":50,"y":50},60]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":3.141592653589793}}"##))
    );
    assert_eq!(
        stringify(&solve("SEA", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},1.5707963267948966]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30.000000000000004,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert_eq!(
        stringify(&solve("SED", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},1.5707963267948966]"##), None)),
        stringify(&want(
            r##"{"arc":{"cx":50.00000000000003,"cy":50.00000000000003,"r":29.999999999999975,"a0":0,"a1":1.5707963267948977}}"##
        ))
    );
    assert_eq!(
        stringify(&solve("SER", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},30]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert_eq!(
        stringify(&solve("SER", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},-30]"##), None)),
        stringify(&want(r##"{"arc":{"cx":80,"cy":80,"r":30,"a0":4.71238898038469,"a1":3.141592653589793}}"##))
    );
    assert_eq!(
        stringify(&solve("CSE", &want(r##"[{"x":50,"y":50},{"x":80,"y":50},{"x":50,"y":80}]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert_eq!(
        stringify(&solve("CSA", &want(r##"[{"x":50,"y":50},{"x":80,"y":50},-1.5707963267948966]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":4.71238898038469,"a1":0}}"##))
    );
    assert_eq!(
        stringify(&solve("CSL", &want(r##"[{"x":50,"y":50},{"x":80,"y":50},60]"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":3.141592653589793}}"##))
    );
    assert_eq!(
        stringify(&solve("CON", &want(r##"[{"x":50,"y":80}]"##), Some(&want(r##"{"x":80,"y":50,"dir":1.5707963267948966}"##)))),
        stringify(&want(
            r##"{"arc":{"cx":50.00000000000003,"cy":50.00000000000003,"r":29.999999999999975,"a0":0,"a1":1.5707963267948977}}"##
        ))
    );
    assert_eq!(stringify(&solve("CON", &want(r##"[{"x":50,"y":80}]"##), None)), stringify(&want(r##"{"error":"direction"}"##)));
    assert_eq!(
        stringify(&solve("3P", &want(r##"[{"x":0,"y":0},{"x":1,"y":1},{"x":2,"y":2}]"##), None)),
        stringify(&want(r##"{"error":"line"}"##))
    );
    assert_eq!(
        stringify(&solve("SCE", &want(r##"[{"x":0,"y":0},{"x":0,"y":0},{"x":1,"y":1}]"##), None)),
        stringify(&want(r##"{"error":"same"}"##))
    );
    assert_eq!(stringify(&solve("SEA", &want(r##"[{"x":0,"y":0},{"x":1,"y":0},0]"##), None)), stringify(&want(r##"{"error":"angle"}"##)));
    assert_eq!(
        stringify(&solve("SCL", &want(r##"[{"x":80,"y":50},{"x":50,"y":50},100]"##), None)),
        stringify(&want(r##"{"error":"chord"}"##))
    );
    assert_eq!(
        stringify(&solve("SER", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},5]"##), None)),
        stringify(&want(r##"{"error":"radius"}"##))
    );
    assert_eq!(
        stringify(&solve("SED", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},0]"##), None)),
        stringify(&want(
            r##"{"arc":{"cx":79.99999999999997,"cy":79.99999999999997,"r":29.99999999999997,"a0":4.712388980384691,"a1":3.1415926535897922}}"##
        ))
    );
    assert_eq!(
        stringify(&solve("SED", &want(r##"[{"x":0,"y":0},{"x":1,"y":0},0]"##), None)),
        stringify(&want(r##"{"error":"direction"}"##))
    );
    assert_eq!(stringify(&solve("zzz", &want(r##"[]"##), None)), stringify(&want(r##"{"error":"method"}"##)));
    assert_eq!(
        stringify(&solve("CON", &want(r##"[{"x":50,"y":80}]"##), Some(&want(r##"{}"##)))),
        stringify(&want(r##"{"error":"direction"}"##))
    );
    assert_eq!(
        stringify(&pointer_value("SCA", &want(r##"[{"x":80,"y":50},{"x":50,"y":50}]"##), &want(r##"{"x":50,"y":80}"##), None)),
        stringify(&want(r##"1.5707963267948966"##))
    );
    assert_eq!(
        stringify(&pointer_value("SEA", &want(r##"[{"x":80,"y":50},{"x":50,"y":80}]"##), &want(r##"{"x":50,"y":80}"##), None)),
        stringify(&want(r##"0"##))
    );
    assert_eq!(
        stringify(&pointer_value("SCL", &want(r##"[{"x":80,"y":50},{"x":50,"y":50}]"##), &want(r##"{"x":50,"y":80}"##), None)),
        stringify(&want(r##"42.42640687119285"##))
    );
    assert_eq!(
        stringify(&pointer_value("SED", &want(r##"[{"x":80,"y":50},{"x":50,"y":80}]"##), &want(r##"{"x":40,"y":60}"##), None)),
        stringify(&want(r##"2.896613990462929"##))
    );
    assert_eq!(
        stringify(&pointer_value("3P", &want(r##"[{"x":80,"y":50},{"x":50,"y":80}]"##), &want(r##"{"x":40,"y":60}"##), None)),
        stringify(&want(r##"{"x":40,"y":60}"##))
    );
    assert_eq!(
        stringify(&pointer_value("CON", &want(r##"[]"##), &want(r##"{"x":50,"y":80}"##), Some(&want(r##"{"x":80,"y":50,"dir":0.0}"##)))),
        stringify(&want(r##"{"x":50,"y":80}"##))
    );
    assert_eq!(
        stringify(&drag("SCA", &want(r##"[{"x":80,"y":50},{"x":50,"y":50}]"##), &want(r##"{"x":50,"y":80}"##), None)),
        stringify(&want(r##"{"arc":{"cx":50,"cy":50,"r":30,"a0":0,"a1":1.5707963267948966}}"##))
    );
    assert!(drag("SCA", &want(r##"[{"x":80,"y":50},{"x":50,"y":50},0.3]"##), &want(r##"{"x":50,"y":80}"##), None).is_null());
    assert_eq!(
        stringify(&drag("CON", &want("[]"), &want(r##"{"x":50,"y":80}"##), Some(&want(r##"{"x":80,"y":50,"dir":0.0}"##)))),
        stringify(&want(
            r##"{"arc":{"cx":79.99999999999997,"cy":79.99999999999997,"r":29.99999999999997,"a0":4.712388980384691,"a1":3.1415926535897922}}"##
        ))
    );
    let arc =
        solve("SEA", &want(r##"[{"x":80,"y":50},{"x":50,"y":80},1.5707963267948966]"##), None).get("arc").cloned().unwrap_or(Value::Null);
    assert_eq!(sweep(&arc), 1.5707963267948966);
    assert_eq!(stringify(&start_point(&arc)), stringify(&want(r##"{"x":80,"y":50}"##)));
    assert_eq!(stringify(&end_point(&arc)), stringify(&want(r##"{"x":50,"y":80}"##)));
    assert_eq!(stringify(&mid_point(&arc)), stringify(&want(r##"{"x":71.21320343559643,"y":71.21320343559643}"##)));
    assert_eq!(
        stringify(&three_points(&arc)),
        stringify(&want(r##"[{"x":80,"y":50},{"x":71.21320343559643,"y":71.21320343559643},{"x":50,"y":80}]"##))
    );
    assert_eq!(stringify(&end_tangent(&arc)), stringify(&want(r##"{"x":50,"y":80,"dir":3.141592653589793}"##)));
}
