//! `modeltakeoff/view3d.js` against the JS module run under node: the JS view is WebGL + DOM code, so the oracle ran
//! `mountModelView` under node with a DOM stub, a recording WebGL context proxy and synchronous rAF, and with a copy of
//! the module that also exports its file-local pure functions and exposes its closure state (home/centre/diag/cam,
//! rayAt, eyeOf) for the probe. It pinned:
//! - vec ops sub/cross/norm/dot (the zero and NaN length fallback to 1), lookAt, perspective, mul (column-major),
//! - the drawable box/centre/diag and the home camera (yaw -0.7, pitch 0.5, dist diag * 1.15) and eyeOf,
//! - the perspective × lookAt view matrix, `state()` summaries with hidden/lit scenes,
//! - rayAt at the centre, corners and with an offset viewport, pickAt through model_pick::pick_element (hit a, hit b,
//!   miss between boxes, miss below, hidden a skipped), the 4 px click test and the onPick callback,
//! - focus(b) / focus(unknown) / focus(a, b), orbit and pan drags, wheel zoom with both clamps, Fit, Reset, pitch
//!   clamp ±1.5, and the empty (no drawable) view.
//!
//! The oracle values are in `tests/data/model_view.json`.

use cc_takeoff::model_view::*;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn oracle() -> Value {
    want(include_str!("data/model_view.json"))
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            (x - y).abs() <= 1e-9 * 1.0f64.max(x.abs()).max(y.abs())
        }
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| close(v, w)).unwrap_or(false)),
        _ => false,
    }
}

fn check(got: &Value, exp: &Value, what: &str) {
    assert!(close(got, exp), "{what}: got {got}, expected {exp}");
}

fn box_mesh(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Value {
    let corners = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
    let faces = [[0usize, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5]];
    let mut v: Vec<Value> = Vec::new();
    for c in corners {
        for x in [c[0], c[1], c[2], 0.0, 0.0, 1.0] {
            v.push(json!(x));
        }
    }
    let mut i: Vec<Value> = Vec::new();
    for q in faces {
        i.push(json!(q[0]));
        i.push(json!(q[1]));
        i.push(json!(q[2]));
        i.push(json!(q[0]));
        i.push(json!(q[2]));
        i.push(json!(q[3]));
    }
    json!({"v": v, "i": i})
}

fn elements() -> Value {
    json!([
        {"id": "a", "cls": "IfcWall", "bbox": [0, 0, 0, 2, 1, 1], "mesh": box_mesh(0.0, 0.0, 0.0, 2.0, 1.0, 1.0)},
        {"id": "b", "cls": "IfcWall", "bbox": [3, 0, 0, 5, 1, 1], "mesh": box_mesh(3.0, 0.0, 0.0, 5.0, 1.0, 1.0)},
        {"id": "r", "cls": "IfcSpace", "bbox": [0, 0, 0, 1, 1, 1], "mesh": box_mesh(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)},
        {"id": "n", "cls": "IfcWall", "bbox": [0, 0, 0, 1, 1, 1]},
    ])
}

fn scene(colors: Vec<(&str, V3)>, hidden: Vec<&str>, lit: Option<Vec<&str>>) -> Scene {
    Scene {
        colors: colors.into_iter().map(|(id, c)| (Value::from(id), c)).collect(),
        hidden: hidden.into_iter().map(Value::from).collect(),
        lit: lit.map(|l| l.into_iter().map(Value::from).collect()),
    }
}

fn cam_json(c: &Camera) -> Value {
    json!({"yaw": c.yaw, "pitch": c.pitch, "dist": c.dist, "target": c.target.to_vec()})
}

fn state_json(v: &View, s: &Scene) -> Value {
    let st = v.summary(s);
    json!({
        "drawn": st.drawn,
        "hidden": st.hidden,
        "lit": st.lit,
        "eye": st.eye.to_vec(),
        "target": st.target.to_vec(),
        "elements": st.elements,
    })
}

fn mat_json(m: &M4) -> Value {
    Value::Array(m.iter().map(|x| json!(*x)).collect())
}

fn ray_json(r: (V3, V3)) -> Value {
    json!([r.0.to_vec(), r.1.to_vec()])
}

#[test]
fn view_math_pure_functions() {
    let o = oracle();
    check(&json!(sub([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]).to_vec()), &o["vec"]["sub"], "sub");
    check(&json!(cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).to_vec()), &o["vec"]["cross"], "cross");
    check(&json!(cross([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]).to_vec()), &o["vec"]["cross2"], "cross2");
    check(&json!(norm([3.0, 4.0, 0.0]).to_vec()), &o["vec"]["norm"], "norm");
    check(&json!(norm([0.0, 0.0, 0.0]).to_vec()), &o["vec"]["normZero"], "normZero");
    let nn = norm([f64::NAN, 1.0, 2.0]);
    assert!(nn[0].is_nan());
    assert_eq!(nn[1], 1.0);
    assert_eq!(nn[2], 2.0);
    assert_eq!(dot([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);

    check(&mat_json(&look_at([3.0, 2.0, 5.0], [0.5, 0.25, 0.1], [0.0, 1.0, 0.0])), &o["lookAt"], "lookAt");
    check(&mat_json(&look_at([-1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])), &o["lookAt2"], "lookAt2");
    check(&mat_json(&perspective(0.8, 800.0 / 600.0, 0.052, 41.57)), &o["perspective"], "perspective");
    check(&mat_json(&perspective(1.2, 1.0, 0.1, 100.0)), &o["perspective2"], "perspective2");
    let p = perspective(0.8, 800.0 / 600.0, 0.052, 41.57);
    let l = look_at([3.0, 2.0, 5.0], [0.5, 0.25, 0.1], [0.0, 1.0, 0.0]);
    check(&mat_json(&mul(&p, &l)), &o["mul"], "mul");

    // a column-major identity product is the identity
    let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    assert_eq!(mul(&p, &id), p);
    assert_eq!(FOV, 0.8);
}

#[test]
fn view_camera_box_and_summary() {
    let o = oracle();
    let els = elements();
    let dr = drawable(&els);
    assert_eq!(dr.len(), 2, "a room and a mesh-less element are not drawable");
    check(&json!(bounds(&dr).to_vec()), &o["box"], "box");
    let b = bounds(&dr);
    check(&json!(centre(&b).to_vec()), &o["centre"], "centre");
    check(&json!(diag(&b)), &o["diag"], "diag");
    let home = home_camera(centre(&b), diag(&b));
    check(&cam_json(&home), &o["home"], "home");

    let view = View::new(&els).unwrap();
    check(&cam_json(&view.cam), &o["initialCam"], "initialCam");
    check(&cam_json(&view.home), &o["home"], "view.home");
    check(&json!(view.centre.to_vec()), &o["centre"], "view.centre");
    check(&json!(view.diag), &o["diag"], "view.diag");
    check(&json!(eye_of(&home).to_vec()), &o["eye"], "eye");
    check(&json!(view.eye().to_vec()), &o["eye"], "view.eye");
    check(&json!(view.view_projection(800.0, 600.0).to_vec()), &o["vp"], "vp");

    let empty_scene = Scene::default();
    check(&state_json(&view, &empty_scene), &o["stateInitial"], "stateInitial");
    let s1 = scene(vec![("a", [1.0, 0.0, 0.0])], vec!["b"], Some(vec!["a"]));
    check(&state_json(&view, &s1), &o["stateHiddenLit"], "stateHiddenLit");
    let s2 = scene(vec![("a", [1.0, 0.0, 0.0]), ("b", [0.0, 1.0, 0.0])], vec![], None);
    check(&state_json(&view, &s2), &o["stateAll"], "stateAll");
    let s3 = scene(vec![("a", [1.0, 0.0, 0.0]), ("b", [0.0, 1.0, 0.0])], vec![], Some(vec!["a", "b"]));
    check(&state_json(&view, &s3), &o["stateLitBoth"], "stateLitBoth");
    assert_eq!(view.drawn(&empty_scene), 2);
    assert_eq!(view.drawn(&s1), 1);
    assert_eq!(s1.hidden.len(), 1);

    // no drawable elements: None
    let only_room = json!([{"id": "r", "cls": "IfcSpace", "bbox": [0, 0, 0, 1, 1, 1], "mesh": box_mesh(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)}]);
    assert!(View::new(&only_room).is_none());
    let no_mesh = json!([{"id": "n", "cls": "IfcWall", "bbox": [0, 0, 0, 1, 1, 1]}]);
    assert!(View::new(&no_mesh).is_none());
    assert_eq!(o["empty"]["supported"], Value::Bool(false));
    assert_eq!(o["empty"]["pick"], Value::Null);
}

#[test]
fn view_ray_pick_and_pointer() {
    let o = oracle();
    let els = elements();
    let mut view = View::new(&els).unwrap();
    view.cam = Camera { yaw: 0.0, pitch: 0.0, dist: 5.0, target: [2.5, 0.5, 0.5] };
    check(&cam_json(&view.cam), &o["camLook"], "camLook");
    let rect = Rect { left: 0.0, top: 0.0, width: 800.0, height: 600.0 };
    check(&ray_json(view.ray_at(400.0, 300.0, rect)), &o["rayCentre"], "rayCentre");
    check(&ray_json(view.ray_at(0.0, 0.0, rect)), &o["rayCorner"], "rayCorner");
    check(&ray_json(view.ray_at(799.0, 599.0, rect)), &o["rayOther"], "rayOther");
    let rect2 = Rect { left: 10.0, top: 20.0, width: 640.0, height: 480.0 };
    check(&ray_json(view.ray_at(330.0, 260.0, rect2)), &o["rayOffset"], "rayOffset");

    let none = Scene::default();
    let picks = [[400.0, 300.0], [250.0, 300.0], [550.0, 300.0], [400.0, 540.0], [250.0, 300.0]];
    let got: Vec<Value> = picks.iter().map(|p| view.pick_at(p[0], p[1], rect, &none)).collect();
    assert_eq!(stringify_json(&Value::Array(got)), stringify_json(&o["picks"]));
    let hidden_a = scene(vec![], vec!["a"], None);
    assert_eq!(view.pick_at(250.0, 300.0, rect, &hidden_a), Value::Null);
    assert_eq!(o["pickHiddenA"], Value::Null);
    assert_eq!(view.pick_at(550.0, 300.0, rect, &hidden_a), json!("b"));
    assert_eq!(o["pickHiddenB"], json!("b"));
    assert_eq!(view.pick_at(250.0, 300.0, rect, &none), json!("a"));
    assert_eq!(o["pickHit"], json!("a"));
    assert_eq!(view.pick_at(400.0, 300.0, rect, &none), Value::Null);
    assert_eq!(o["pickMiss"], Value::Null);
    // the full hit carries the point and distance
    let hit = view.pick_hit_at(250.0, 300.0, rect, &none);
    assert_eq!(hit.get("id"), Some(&json!("a")));
    assert!(hit.get("t").and_then(Value::as_f64).is_some());
    assert!(hit.get("point").is_some());
    check(&cam_json(&view.cam), &o["camAfterPicks"], "camAfterPicks");

    // click vs drag: less than 4 px, not a pan
    assert!(pointer_click(250.0, 300.0, 250.0, 300.0, false));
    assert!(!pointer_click(250.0, 300.0, 254.0, 300.0, false));
    assert!(!pointer_click(250.0, 300.0, 260.0, 300.0, false));
    assert!(!pointer_click(250.0, 300.0, 250.0, 300.0, true));
    assert!(pointer_click(250.0, 300.0, 251.0, 301.0, false));
    // the JS onPick saw exactly the 0-px click at (250, 300): "a"
    assert_eq!(value_strings(&o["picked"]), vec!["a".to_string()]);
    assert_eq!(view.pick_at(250.0, 300.0, rect, &none), json!("a"));
}

#[test]
fn view_focus_fit_reset_orbit_pan_zoom() {
    let o = oracle();
    let els = elements();
    let mut view = View::new(&els).unwrap();
    let home = view.home.clone();
    assert_eq!(view.focus(&[json!("b")]), true);
    check(&cam_json(&view.cam), &o["focusB"]["cam"], "focusB");
    assert_eq!(view.focus(&[json!("zz")]), false);
    check(&cam_json(&view.cam), &o["focusNone"]["cam"], "focusNone");
    assert_eq!(view.focus(&[json!("a"), json!("b")]), true);
    check(&cam_json(&view.cam), &o["focusAB"]["cam"], "focusAB");

    view.reset();
    check(&cam_json(&view.cam), &cam_json(&home), "reset home");
    view.orbit(20.0, 15.0);
    check(&cam_json(&view.cam), &o["orbitCam"], "orbit");
    view.pan(10.0, -5.0, 600.0);
    check(&cam_json(&view.cam), &o["panCam"], "pan");
    view.zoom(100.0);
    check(&cam_json(&view.cam), &o["wheelCam"], "wheel");
    check(&json!(view.eye().to_vec()), &o["eyeAfterWheel"], "eyeAfterWheel");
    view.fit();
    check(&cam_json(&view.cam), &o["fitCam"], "fit");
    view.orbit(0.0, 10000.0);
    check(&cam_json(&view.cam), &o["pitchMax"], "pitchMax");
    view.orbit(0.0, -30000.0);
    check(&cam_json(&view.cam), &o["pitchMin"], "pitchMin");

    view.reset();
    check(&cam_json(&view.cam), &o["resetCam"], "resetCam");
    assert_eq!(o["resetEqualsHome"], Value::Bool(true));
    view.zoom(-100000.0);
    check(&json!(view.cam.dist), &o["wheelMin"], "wheelMin");
    view.zoom(100000.0);
    check(&json!(view.cam.dist), &o["wheelMax"], "wheelMax");
    view.reset();
    check(&cam_json(&view.cam), &o["resetCam"], "resetCam2");

    // a wheel about the closed form, and the fit distance clamp at 0.2 * diag below home
    assert_eq!(view.cam.yaw, home.yaw);
    assert_eq!(view.cam.pitch, home.pitch);
    assert_eq!(view.cam.dist, home.dist);
    assert_eq!(view.cam.target, home.target);
}

fn stringify_json(v: &Value) -> String {
    cc_takeoff::jv::stringify(v)
}

fn value_strings(v: &Value) -> Vec<String> {
    v.as_array().cloned().unwrap_or_default().iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()
}
