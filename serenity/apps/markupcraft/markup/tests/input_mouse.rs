//! `input-mouse.js` against the JS module run under node: the default profile, the mouse value, wheelFactor,
//! panButton/action3d before and after setMouse, the onMouse subscriber (called now and on every change, not after
//! unsubscribe), and dragSelect.

use cc_markup::input_mouse::InputMouse;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_input_mouse() {
    let mut m = InputMouse::new();
    assert_eq!(stringify(&m.mouse()), stringify(&want(r##"{"wheel":1,"zoomSpeed":1,"pan2d":["middle","right"],"orbit3d":null}"##)));
    assert_eq!(m.wheel_factor(), 1.0);
    assert_eq!([m.pan_button(0), m.pan_button(1), m.pan_button(2)], [false, true, true]);
    assert_eq!([m.action_3d(0), m.action_3d(1), m.action_3d(2)], [Value::Null, Value::Null, Value::Null]);
    assert!(!m.drag_select());
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Value>::new()));
    let s2 = seen.clone();
    let h = m.on_mouse(Box::new(move |v: &Value| s2.borrow_mut().push(v.get("wheel").cloned().unwrap_or(Value::Null))));
    let prof = want(r##"{"wheel":-1,"zoomSpeed":2,"pan2d":["left"],"orbit3d":{"left":"orbit","middle":"zoom","right":"none"}}"##);
    m.set_mouse(prof);
    assert_eq!(stringify(&Value::Array(seen.borrow().clone())), stringify(&want(r##"[1,-1]"##)));
    assert_eq!(
        stringify(&m.mouse()),
        stringify(&want(r##"{"wheel":-1,"zoomSpeed":2,"pan2d":["left"],"orbit3d":{"left":"orbit","middle":"zoom","right":"none"}}"##))
    );
    assert_eq!(m.wheel_factor(), -2.0);
    assert_eq!([m.pan_button(0), m.pan_button(1), m.pan_button(2)], [true, false, false]);
    assert_eq!(
        stringify(&Value::Array(vec![m.action_3d(0), m.action_3d(1), m.action_3d(2)])),
        stringify(&want(r##"["orbit","zoom","none"]"##))
    );
    m.off_mouse(h);
    m.set_mouse(want(r##"{"wheel":1,"zoomSpeed":1,"pan2d":["middle"],"orbit3d":{"left":"pan"}}"##));
    assert_eq!(stringify(&Value::Array(seen.borrow().clone())), stringify(&want(r##"[1,-1]"##)));
    m.set_drag_select(true);
    assert!(m.drag_select());
    assert_eq!(stringify(&m.action_3d(0)), stringify(&Value::from("pan")));
    assert_eq!(stringify(&m.action_3d(1)), stringify(&Value::from("none")));
}
