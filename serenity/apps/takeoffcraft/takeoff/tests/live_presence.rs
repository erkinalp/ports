//! `live-presence.js`'s pure helpers against the JS module's own answers (run under node): the people colours, the
//! cleaned names, the presence body sent and read, the capped boxes, the box round a model object's points, the box on
//! screen and the ease of a shown point.

use cc_takeoff::jv;
use cc_takeoff::live_presence::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

#[test]
fn people_have_colours_and_clean_names() {
    let c = |v: Value| person_colour(Some(&v));
    assert_eq!(c(json!(0)), "#c8102e");
    assert_eq!(c(json!(1)), "#c8102e");
    assert_eq!(c(json!(8)), "#008c9e");
    assert_eq!(c(json!(9)), "#c8102e");
    assert_eq!(c(json!(-1)), "#6a3fd6");
    assert_eq!(c(json!("abc")), "#c8102e");
    assert_eq!(clean_name(Some(&json!(" A\tB\nC  D ")), NAME_MAX), "A B C D");
    assert_eq!(clean_name(Some(&json!("ABCDEFGHIJ")), 5), "ABCD…");
    assert_eq!(clean_name(None, NAME_MAX), "");
    // control characters and direction overrides become spaces, then collapse
    assert_eq!(clean_name(Some(&json!("a\u{202e}b\u{7f}c")), 24), "a b c");
}

#[test]
fn the_presence_body_is_checked_and_rounded() {
    let b = presence_body(Some(&json!(" K-101 ")), Some(&json!([1.23456, 2])), Some(&json!([[0, 0, 1.11111, 1]])), Some(&json!("wall")));
    assert!(same(&b, &json!({"sp":"K-101","cur":[1.235,2],"sel":[[0,0,1.111,1]],"cmd":"wall"})));
    let b = presence_body(Some(&json!("x")), Some(&json!([1, 2, 3, 4])), None, Some(&json!("")));
    assert!(same(&b, &json!({"sp":"x","cur":null,"sel":null,"cmd":""})));
    assert_eq!(read_presence(None), None);
    assert_eq!(read_presence(Some(&json!(null))), None);
    assert_eq!(read_presence(Some(&json!(5))), None);
    let r = read_presence(Some(&json!({"sp":123,"cur":[1.23456,2.5],"sel":[[0,0,1,1],"x",[1,2,3]],"cmd":"  a  b "})));
    assert!(same(&r.unwrap_or(Value::Null), &json!({"sp":"","cur":[1.235,2.5],"sel":[[0,0,1,1]],"cmd":"a b"})));
}

#[test]
fn boxes_are_capped_measured_and_projected() {
    let capped = cap_boxes(Some(&json!([[0, 0, 1, 1], [2, 2, 3, 3], [4, 4, 5, 5]])), 2);
    assert!(same(
        &Value::Array(capped.iter().map(|b| Value::Array(b.iter().map(|x| json!(*x)).collect())).collect()),
        &json!([[0, 0, 1, 1], [2, 2, 5, 5]])
    ));
    let p = points_box(Some(&json!({"pts":[{"x":0,"y":1,"z":2}],"a":[[1,2,3],[4,5,6]]})), 3, 4);
    assert!(same(&p.unwrap_or(Value::Null), &json!([0, 1, 2, 4, 5, 6])));
    let p = points_box(Some(&json!({"x":1,"y":2})), 2, 4);
    assert!(same(&p.unwrap_or(Value::Null), &json!([1, 2, 1, 2])));
    assert_eq!(points_box(Some(&json!({"a":1})), 2, 4), None);
    let conv = |c: &[f64]| -> Option<[f64; 2]> { if c.len() == 2 { Some([c[0] * 2.0, c[1] * 3.0]) } else { Some([c[0], c[1]]) } };
    let r = box_rect(&[0.0, 0.0, 1.0, 1.0], &mut |c| conv(c));
    assert_eq!(r, Some([0.0, 0.0, 2.0, 3.0]));
    let r = box_rect(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &mut |c| conv(c));
    assert_eq!(r, Some([0.0, 0.0, 1.0, 1.0]));
    let r = box_rect(&[0.0, 0.0, 1.0, 1.0], &mut |_| None);
    assert_eq!(r, None);
}

#[test]
fn a_shown_point_eases_toward_the_newest() {
    let e = ease(Some(&[0.0, 0.0]), Some(&[10.0, 20.0]), 70.0, 70.0).unwrap_or_default();
    assert!((e[0] - 6.321_205_588_285_577).abs() < 1e-12 && (e[1] - 12.642_411_176_571_153).abs() < 1e-12);
    assert_eq!(ease(None, Some(&[1.0, 2.0]), 70.0, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0, 0.0]), Some(&[1.0, 2.0]), f64::INFINITY, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0]), Some(&[1.0, 2.0]), 70.0, 70.0), Some(vec![1.0, 2.0]));
    assert_eq!(ease(Some(&[0.0]), None, 70.0, 70.0), None);
}

#[test]
fn cameras_mark_and_project_views() {
    let ts = |c: &[f64]| -> Option<[f64; 2]> { Some([c[0] * 100.0, (c[1] + 1.0) * 100.0]) };
    let p = json!({"vw":{"k":"3d","e":[1,0,0],"t":[0,0,0]},"sp":"A"});
    let m = camera_mark(Some(&p), "A", &mut |c| ts(c), 500.0, 400.0, None).unwrap_or(Value::Null);
    assert_eq!(jv::stringify(&m), r#"{"at":[100,100],"dir":[-1,0],"line":34}"#);
    // not for another space
    assert_eq!(camera_mark(Some(&p), "B", &mut |c| ts(c), 500.0, 400.0, None), None);
    // someone on this window's own eye is left out; a distant one is not
    let near = json!({"k":"3d","e":[1.001,0,0],"t":[0,0,0]});
    assert_eq!(camera_mark(Some(&p), "A", &mut |c| ts(c), 500.0, 400.0, Some(&near)), None);
    let far = json!({"k":"3d","e":[2,0,0],"t":[0,0,0]});
    let m2 = camera_mark(Some(&p), "A", &mut |c| ts(c), 500.0, 400.0, Some(&far)).unwrap_or(Value::Null);
    assert_eq!(jv::stringify(&m2), r#"{"at":[100,100],"dir":[-1,0],"line":34}"#);
    // off the view
    let off = json!({"vw":{"k":"3d","e":[10,0,0],"t":[0,0,0]},"sp":"A"});
    assert_eq!(camera_mark(Some(&off), "A", &mut |c| ts(c), 500.0, 400.0, None), None);
    // looking along the line of sight: a point with no direction
    let same = camera_mark(Some(&p), "A", &mut |_c| Some([100.0, 100.0]), 500.0, 400.0, None).unwrap_or(Value::Null);
    assert_eq!(jv::stringify(&same), r#"{"at":[100,100],"dir":null,"line":0}"#);
    // the "Show cameras" switch
    assert!(cameras_on(None));
    assert!(cameras_on(Some(&json!("1"))));
    assert!(!cameras_on(Some(&json!("0"))));
    assert_eq!(cameras_setting(true), None);
    assert_eq!(cameras_setting(false), Some("0"));
    // threeView with identity matrices (the values from the JS module run under node)
    let i = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    assert_eq!(three_to_screen(&i, &i, [0.5, 0.5, 0.0], 100.0, 100.0, 1.0), Some([75.0, 25.0]));
    assert_eq!(three_to_screen(&i, &i, [0.5, 0.5, 2.0], 100.0, 100.0, 1.0), None);
    assert_eq!(three_to_model(Some(&i), Some(&i), Some([0.0, 0.0, 0.0]), 25.0, 75.0, 100.0, 100.0, 1.0), Some([-0.5, -0.5, 0.0]));
    assert_eq!(three_to_model(Some(&i), Some(&i), Some([0.0, 0.0, 0.0]), 50.0, 50.0, 100.0, 100.0, 1.0), Some([0.0, 0.0, 0.0]));
    assert_eq!(three_to_screen(&i, &i, [1.0, 1.0, 0.0], 100.0, 100.0, 2.0), Some([150.0, -50.0]));
    assert_eq!(three_to_model(Some(&i), Some(&i), Some([0.0, 0.0, 0.0]), 25.0, 75.0, 100.0, 100.0, 2.0), Some([-0.25, -0.25, 0.0]));
    assert_eq!(three_to_model(None, Some(&i), Some([0.0, 0.0, 0.0]), 25.0, 75.0, 100.0, 100.0, 1.0), None);
}

#[test]
fn the_people_list_is_ordered_me_host_then_colour() {
    let peers = vec![
        (5.0, json!({"name":"E","role":"member","state":"live"})),
        (2.0, json!({"name":"B","role":"host"})),
        (3.0, json!({"name":"C","state":"gone"})),
        (4.0, json!({"name":"D","state":"removed"})),
        (6.0, json!({"name":"F","state":"left"})),
        (1.0, json!({"name":"A"})),
    ];
    let out = people_order(&peers, Some((1.0, "member", "Me")));
    let ids: Vec<f64> = out.iter().map(|(c, _)| *c).collect();
    // me (1) first — listed by the client, not duplicated; the host (2) next; then the rest by colour; gone/removed/left out
    assert_eq!(ids, vec![1.0, 2.0, 5.0]);
    // when the client has not listed this window, it is added in front with its colour, role and name
    let out2 = people_order(&peers, Some((7.0, "host", "Teacher")));
    let ids2: Vec<f64> = out2.iter().map(|(c, _)| *c).collect();
    assert_eq!(ids2, vec![7.0, 2.0, 1.0, 5.0]);
    assert_eq!(out2.first().and_then(|(_, p)| p.get("name")), Some(&json!("Teacher")));
    assert_eq!(out2.first().and_then(|(_, p)| p.get("role")), Some(&json!("host")));
    // no host: others by colour number
    let out3 = people_order(&[(9.0, json!({"name":"I"})), (3.0, json!({"name":"C"}))], Some((8.0, "member", "Me")));
    let ids3: Vec<f64> = out3.iter().map(|(c, _)| *c).collect();
    assert_eq!(ids3, vec![8.0, 3.0, 9.0]);
}

#[test]
fn the_people_list_rows_carry_their_state() {
    let peers = vec![(1.0, json!({"name":"Alice"})), (2.0, json!({"name":"  B\u{0}ob  ","role":"host"})), (4.0, json!({}))];
    let presence = vec![(1.0, json!({"cmd":" Line ","sp":"h:2"})), (2.0, json!({"cmd":""}))];
    let edits = vec![(1.0, json!({"n":3,"at":1000.0})), (2.0, json!({"n":0})), (4.0, json!({"n":2,"at":119000.0}))];
    let rows = person_rows(&peers, Some((1.0, "member", "Alice")), &presence, &edits, 121000.0);
    assert_eq!(rows.len(), 3);
    let r0 = rows.first().cloned().unwrap_or(json!(null));
    assert_eq!(r0["c"], json!(1.0));
    assert_eq!(r0["me"], json!(true));
    assert_eq!(r0["host"], json!(false));
    assert_eq!(r0["name"], json!("Alice"));
    assert_eq!(r0["colour"], json!("#c8102e"));
    assert_eq!(r0["cmd"], json!("Line"), "the command is cleaned");
    assert_eq!(r0["sp"], json!("h:2"));
    assert_eq!(r0["edits"], json!(3.0));
    assert_eq!(r0["ago"], json!({"key": "live.class.edited_min", "n": 2.0}));
    let r1 = rows.get(1).cloned().unwrap_or(json!(null));
    assert_eq!(r1["c"], json!(2.0));
    assert_eq!(r1["host"], json!(true));
    assert_eq!(r1["name"], json!("B ob"), "control characters become spaces, whitespace is collapsed");
    assert_eq!(r1["edits"], json!(0.0));
    assert_eq!(r1["ago"], json!(null));
    let r2 = rows.get(2).cloned().unwrap_or(json!(null));
    assert_eq!(r2["c"], json!(4.0));
    assert_eq!(r2["name"], json!(""), "no name: the UI says someone");
    assert_eq!(r2["edits"], json!(2.0));
    assert_eq!(r2["ago"], json!({"key": "live.class.edited_now", "n": 0.0}));
}

#[test]
fn the_presence_overlay_lists_here_and_away_people() {
    let peers = vec![
        (1.0, json!({"name":"Me"})),
        (2.0, json!({"name":"Bob"})),
        (3.0, json!({"name":"Gone","state":"gone"})),
        (4.0, json!({"name":"Away"})),
        (5.0, json!({"name":"Edge"})),
        (6.0, json!({"name":"Sel"})),
        (8.0, json!({"name":"NullPres"})),
    ];
    let presence = vec![
        (1.0, json!({"sp":"h:2","cur":[1,1]})),
        (2.0, json!({"sp":"h:2","cur":[10,20],"sel":[[0,0,1,1]],"cmd":"Line"})),
        (3.0, json!({"sp":"h:2","cur":[1,2]})),
        (4.0, json!({"sp":"other","cur":[5,5]})),
        (5.0, json!({"sp":"h:2","cur":[9999,5]})),
        (6.0, json!({"sp":"h:2","sel":[[0,0,1,1]],"cur":null})),
        (7.0, json!({"sp":"h:2","cur":[1,2]})),
        (8.0, Value::Null),
    ];
    let mut ts = |p: &[f64]| -> Option<[f64; 2]> { Some([p[0], p[1]]) };
    let out = presence_overlay(Some(1.0), &presence, &peers, "h:2", &mut ts, 100.0, 80.0);
    let here = out["here"].as_array().cloned().unwrap_or_default();
    let ids: Vec<f64> = here.iter().filter_map(|r| r.get("c").and_then(Value::as_f64)).collect();
    // me, the gone peer and the null presence are left out; a peer-less entry is still drawn
    assert_eq!(ids, vec![2.0, 5.0, 6.0, 7.0]);
    let r2 = here.first().cloned().unwrap_or(json!(null));
    assert_eq!(r2["name"], json!("Bob"));
    assert_eq!(r2["colour"], json!("#1f6fd1"));
    assert_eq!(r2["label"], json!("Bob \u{2014} Line"));
    assert_eq!(r2["cmd"], json!("Line"));
    assert_eq!(r2["point"], json!([10.0, 20.0]));
    assert_eq!(r2["boxes"], json!([[0.0, 0.0, 1.0, 1.0]]));
    // off the view by more than 20 px: no pointer
    assert_eq!(here.get(1).and_then(|r| r.get("point")), Some(&Value::Null));
    // a selection without a pointer: boxes still there
    let r6 = here.get(2).cloned().unwrap_or(json!(null));
    assert_eq!(r6["point"], Value::Null);
    assert_eq!(r6["boxes"], json!([[0.0, 0.0, 1.0, 1.0]]));
    // no peer entry: still drawn, empty name and label
    let r7 = here.get(3).cloned().unwrap_or(json!(null));
    assert_eq!(r7["name"], json!(""));
    assert_eq!(r7["label"], json!(""));
    assert_eq!(r7["colour"], json!("#6a3fd6"));
    // someone on another space: the away list
    let away = out["away"].as_array().cloned().unwrap_or_default();
    assert_eq!(away.len(), 1);
    assert_eq!(away[0]["c"], json!(4.0));
    assert_eq!(away[0]["sp"], json!("other"));
    assert_eq!(away[0]["name"], json!("Away"));
    assert_eq!(away[0]["colour"], json!("#b5179e"));
}

#[test]
fn the_presence_overlay_eases_pointers_and_cameras() {
    use cc_takeoff::live_presence::{OverlayState, ease, presence_others};
    let peers = vec![(2.0, json!({"name":"B"})), (3.0, json!({"name":"C"})), (4.0, json!({"name":"D"}))];
    let presence = vec![
        (2.0, json!({"sp":"h:1","cur":[10,0]})),
        (3.0, json!({"sp":"h:1","cur":null})),
        (4.0, json!({"sp":"h:1","cur":null,"vw":{"k":"3d","e":[1,0,0],"t":[0,0,0]}})),
    ];
    let others = presence_others(None, &presence, &peers);
    assert_eq!(others.len(), 3);
    assert_eq!(others[0].1["cur"], json!([10.0, 0.0]));
    assert_eq!(others[2].1["vw"]["k"], json!("3d"));
    let mut st = OverlayState::default();
    // frame 1: own view is not 3D — the pointer snaps to its first point, there is no camera, no pointer stays null
    let f1 = st.frame(&others, false, 16.0);
    assert_eq!(f1[0].1["point"], json!([10.0, 0.0]));
    assert_eq!(f1[1].1["point"], Value::Null);
    assert_eq!(f1[2].1["cam"], Value::Null);
    // frame 2: c2 moves to 20; dt 70 eases it (tau 70). c4's camera snaps to its first eye/target
    let mut o2 = others.clone();
    o2[0].1["cur"] = json!([20.0, 0.0]);
    let f2 = st.frame(&o2, true, 70.0);
    let want = ease(Some(&[10.0, 0.0]), Some(&[20.0, 0.0]), 70.0, 70.0).unwrap_or_default();
    assert_eq!(f2[0].1["point"], json!(want));
    assert_eq!(f2[2].1["cam"], json!({"e":[1.0,0.0,0.0],"t":[0.0,0.0,0.0]}));
    // frame 3: c4's eye moves; dt 70 eases it, the target stays
    let mut o3 = o2.clone();
    o3[2].1["vw"]["e"] = json!([2.0, 0.0, 0.0]);
    let f3 = st.frame(&o3, true, 70.0);
    let want_e = ease(Some(&[1.0, 0.0, 0.0]), Some(&[2.0, 0.0, 0.0]), 70.0, 70.0).unwrap_or_default();
    assert_eq!(f3[2].1["cam"]["e"], json!(want_e));
    assert_eq!(f3[2].1["cam"]["t"], json!([0.0, 0.0, 0.0]));
    // a person who leaves is forgotten
    let f4 = st.frame(&o3[..1], true, 16.0);
    assert_eq!(f4.len(), 1);
    assert_eq!(st.shown.len(), 1);
    assert!(st.cams.is_empty());
    // a person with no pointer: their point is null and the shown point goes
    let mut o5 = o3.clone();
    o5[0].1["cur"] = Value::Null;
    let f5 = st.frame(&o5[..1], false, 16.0);
    assert_eq!(f5[0].1["point"], Value::Null);
    assert!(st.shown.is_empty());
}

#[test]
fn the_people_list_bits_follow_the_row() {
    let row = json!({"cmd": "Line", "sp": "h:2", "edits": 3.0, "ago": {"key": "live.class.edited_min", "n": 2.0}});
    assert_eq!(
        person_bits(&row),
        vec!["Running Line".to_string(), "On h:2".to_string(), "Edited 2 min ago".to_string(), "Edits: 3".to_string()]
    );
    assert_eq!(person_line(&row), "Running Line · On h:2 · Edited 2 min ago · Edits: 3");
    // no command, no space, no edits
    let quiet = json!({"cmd": "", "sp": "", "edits": 0.0, "ago": null});
    assert_eq!(person_bits(&quiet), vec!["No edits yet".to_string()]);
    // edits with no ago: the count only
    let count = json!({"cmd": "", "sp": "x", "edits": 2.0, "ago": null});
    assert_eq!(person_line(&count), "On x · Edits: 2");
    // a very long space is cut to 40 chars in the row
    let long = "a".repeat(60);
    let l = person_line(&json!({"cmd": "", "sp": long, "edits": 0.0, "ago": null}));
    assert_eq!(l, format!("On {}… · No edits yet", "a".repeat(39)));
}

#[test]
fn the_people_list_who_and_follow_words() {
    // row()'s first line: You / the cleaned name / "someone", with " · host" after a host's
    assert_eq!(person_who(&json!({"name": "Alice", "host": false}), true), "You");
    assert_eq!(person_who(&json!({"name": "Alice", "host": false}), false), "Alice");
    assert_eq!(person_who(&json!({"name": "", "host": false}), false), "someone");
    assert_eq!(person_who(&json!({"name": "Bob", "host": true}), false), "Bob \u{00b7} host");
    assert_eq!(person_who(&json!({"name": "Alice", "host": true}), true), "You \u{00b7} host");
    // the follow button: Follow / Stop following
    assert_eq!(person_follow_label(false), "Follow");
    assert_eq!(person_follow_label(true), "Stop following");
}

#[test]
fn the_presence_overlay_geometry_follows_the_js() {
    // the pointer arrow: the polygon's four corners at the point
    let a = presence_arrow([10.0, 20.0]);
    assert_eq!(a, [[10.0, 20.0], [13.0, 34.0], [16.5, 29.0], [22.0, 29.0]]);
    // label(): tw = text_w + 8; x clamped to [2, w - tw - 2], y to [15, h - 4]
    assert_eq!(label_place(0.0, 0.0, 30.0, 100.0, 80.0), [2.0, 15.0]);
    assert_eq!(label_place(200.0, 100.0, 30.0, 100.0, 80.0), [60.0, 76.0]);
    assert_eq!(label_place(10.0, 40.0, 30.0, 100.0, 80.0), [10.0, 40.0]);
    // the camera name: left of the glyph when the lens looks right, else right of it
    assert_eq!(camera_label_x(100.0, Some([0.5, 0.0]), 40.0), 38.0);
    assert_eq!(camera_label_x(100.0, Some([0.2, 0.0]), 40.0), 114.0);
    assert_eq!(camera_label_x(100.0, Some([-0.8, 0.0]), 40.0), 114.0);
    assert_eq!(camera_label_x(100.0, None, 40.0), 114.0);
}

#[test]
fn the_camera_glyph_rotates_its_box_lens_and_line() {
    let near = |a: &Value, b: &Value| {
        let (a, b) = (a.as_array().cloned().unwrap_or_default(), b.as_array().cloned().unwrap_or_default());
        a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 1e-9)
    };
    // looking right: upright, the line from (12,0) to (line,0)
    let g = camera_glyph(&json!({"at": [100, 50], "dir": [1, 0], "line": 20})).unwrap_or(Value::Null);
    assert!(near(&g["body"], &json!([[91, 44], [104, 44], [104, 56], [91, 56]])));
    assert!(near(&g["lens"], &json!([[104, 48], [112, 44], [112, 56], [104, 52]])));
    assert!(near(&g["line"], &json!([[112, 50], [120, 50]])));
    // looking down (+y): the box and lens turn a quarter turn
    let g = camera_glyph(&json!({"at": [100, 50], "dir": [0, 1], "line": 20})).unwrap_or(Value::Null);
    assert!(near(&g["body"], &json!([[106, 41], [106, 54], [94, 54], [94, 41]])));
    assert!(near(&g["lens"], &json!([[102, 54], [106, 62], [94, 62], [98, 54]])));
    assert!(near(&g["line"], &json!([[100, 62], [100, 70]])));
    // no direction: upright, no line; a short line (<= 13) is not drawn either
    let g = camera_glyph(&json!({"at": [100, 50]})).unwrap_or(Value::Null);
    assert!(near(&g["body"], &json!([[91, 44], [104, 44], [104, 56], [91, 56]])));
    assert!(g["line"].is_null());
    let g = camera_glyph(&json!({"at": [100, 50], "dir": [1, 0], "line": 13})).unwrap_or(Value::Null);
    assert!(g["line"].is_null());
    // no at: no glyph
    assert_eq!(camera_glyph(&json!({"dir": [1, 0]})), None);
}

#[test]
fn camera_marks_pipe_the_other_peoples_cameras() {
    let vw = json!({"k": "3d", "e": [1, 2, 3], "t": [0, 0, 0]});
    let mut px = |p: &[f64]| Some([p[0] * 10.0, p[1] * 10.0]);
    let p = json!({"sp": "h:0", "vw": vw});
    let others = vec![(7.0, json!({"name": "Ann", "colour": "#112233", "presence": p}))];
    let marks = camera_marks(&others, "h:0", &mut px, 400.0, 300.0, None);
    assert_eq!(marks.len(), 1);
    let m = &marks[0];
    assert_eq!(m.get("c").and_then(Value::as_f64), Some(7.0));
    assert_eq!(m.get("name").and_then(Value::as_str), Some("Ann"));
    assert_eq!(m.get("colour").and_then(Value::as_str), Some("#112233"));
    let at = m.get("at").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(at.len() == 2 && (at[0].as_f64().unwrap_or(0.0) - 10.0).abs() < 1e-9 && (at[1].as_f64().unwrap_or(0.0) - 20.0).abs() < 1e-9);
    // dir is the unit vector from the eye toward the target on screen; the line is the shorter of 34 and that distance
    let d = m.get("dir").and_then(Value::as_array).cloned().unwrap_or_default();
    let (dx, dy) = (d.first().and_then(Value::as_f64).unwrap_or(0.0), d.get(1).and_then(Value::as_f64).unwrap_or(0.0));
    assert!((dx + 10.0 / 500f64.sqrt()).abs() < 1e-9 && (dy + 20.0 / 500f64.sqrt()).abs() < 1e-9);
    assert!((m.get("line").and_then(Value::as_f64).unwrap_or(0.0) - 500f64.sqrt()).abs() < 1e-9);
    // the same camera as ours, or another space, or no line of sight: no mark
    let same = json!({"k": "3d", "e": [1, 2, 3], "t": [0, 0, 0]});
    assert!(camera_marks(&others, "h:0", &mut px, 400.0, 300.0, Some(&same)).is_empty());
    assert!(camera_marks(&others, "h:1", &mut px, 400.0, 300.0, None).is_empty());
    let other = json!({"k": "3d", "e": [9, 9, 9], "t": [0, 0, 0]});
    assert_eq!(camera_marks(&others, "h:0", &mut px, 400.0, 300.0, Some(&other)).len(), 1, "a different camera is drawn");
    let mut none = |_: &[f64]| None;
    assert!(camera_marks(&others, "h:0", &mut none, 400.0, 300.0, None).is_empty(), "behind the camera: no mark");
}
